//! What's shown in Properties of what's picked on a page of states: an arrow, with
//! all that has to be so for it, or a state.

use super::materials::file_row_or;
use super::states_page::{Picked, fact_words, number_words, state_name};
use crate::ui::fields::{self, Number as Typed};
use crate::ui::icons::Icon;
use crate::ui::theme::size;
use crate::ui::widgets;
use eframe::egui::Ui;
use game::in3d::Known3;
use game::mixes::Number;
use game::states3::{Arrow, Fact, LONGEST, MOST_ASKED, Part, States, When};

/// How many letters an arrow's words are cut to.
const LETTERS: usize = 42;

/// `when` as its arrow says it.
fn words_of(when: &When) -> String {
    let short = |v: f32| super::cards3d::short(v);
    match when {
        When::Asked(ask) => format!("{ask} is asked for"),
        When::Ended => "At its end".to_string(),
        When::Nearly => "Near its end".to_string(),
        When::Over(number, than) => format!("{} over {}", number_words(number), short(*than)),
        When::Under(number, than) => format!("{} under {}", number_words(number), short(*than)),
        When::Is(Fact::Ground, false) => "Not on ground".to_string(),
        When::Is(Fact::Swims, false) => "Doesn't swim".to_string(),
        When::Is(Fact::Crouches, false) => "Stands up".to_string(),
        When::Is(Fact::Own(name), false) => format!("Not {name}"),
        When::Is(fact, true) => fact_words(fact).to_string(),
    }
}

/// What's written on `arrow`.
pub(super) fn arrow_words(arrow: &Arrow) -> String {
    if arrow.when.is_empty() {
        return "Never: say when".to_string();
    }
    let all: Vec<String> = arrow.when.iter().map(words_of).collect();
    let mut words = all.join(" and ");
    if arrow.lasting > 0.0 {
        words = format!("{words}, for {} s", super::cards3d::short(arrow.lasting));
    }
    if arrow.from.is_empty() {
        words = format!("From any: {words}");
    }
    if words.chars().count() > LETTERS {
        words = words.chars().take(LETTERS - 1).chain(['…']).collect();
    }
    words
}

/// All that can be asked of an arrow, as it's listed: `own` being the fields of
/// the game's own components, each with whether it's a switch.
fn choices(states: &States, own: &[(String, bool)]) -> Vec<(String, When)> {
    let asks = states.asks.iter();
    let mut all: Vec<When> = asks.map(|ask| When::Asked(ask.clone())).collect();
    all.extend([When::Ended, When::Nearly]);
    let numbers = [Number::Speed, Number::Ahead, Number::Side, Number::Up];
    all.extend(numbers.map(|number| When::Over(number, 0.0)));
    for fact in [Fact::Ground, Fact::Swims, Fact::Crouches] {
        all.extend([true, false].map(|on| When::Is(fact.clone(), on)));
    }
    for (name, is_switch) in own {
        if *is_switch {
            all.extend([true, false].map(|on| When::Is(Fact::Own(name.clone()), on)));
        } else {
            all.push(When::Over(Number::Own(name.clone()), 0.0));
        }
    }
    let named = |when: When| {
        let words = match &when {
            When::Over(number, _) => number_words(number).to_string(),
            when => words_of(when),
        };
        (words, when)
    };
    all.into_iter().map(named).collect()
}

/// Whether two ask the same, whatever number they're for.
fn alike(a: &When, b: &When) -> bool {
    let number = |when: &When| match when {
        When::Over(number, _) | When::Under(number, _) => Some(number.clone()),
        _ => None,
    };
    match (number(a), number(b)) {
        (Some(a), Some(b)) => a == b,
        (None, None) => a == b,
        _ => false,
    }
}

/// The rows of one thing an arrow asks, the `n`th: whether it's to be taken away.
fn when_rows(ui: &mut Ui, when: &mut When, n: usize, choices: &[(String, When)]) -> bool {
    let label = if n == 0 { "Goes when" } else { "And only if" };
    let mut gone = false;
    let there = choices.iter().position(|(_, own)| alike(own, when));
    let mut words: Vec<&str> = choices.iter().map(|(words, _)| words.as_str()).collect();
    let lost = format!("{}, which is gone", words_of(when));
    if there.is_none() {
        words.push(&lost);
    }
    let mut chosen = there.unwrap_or(choices.len());
    fields::row(ui, label, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP;
            let wide = ui.available_width() - size::ICON_BUTTON - size::GAP;
            let name = format!("{label} {n}");
            if fields::dropdown(ui, &name, &mut chosen, &words, wide)
                && let Some((_, now)) = choices.get(chosen)
            {
                *when = match (now, &*when) {
                    // Another number is for as much as the one before.
                    (When::Over(now, _), When::Over(_, than)) => When::Over(now.clone(), *than),
                    (When::Over(now, _), When::Under(_, than)) => When::Under(now.clone(), *than),
                    (now, _) => now.clone(),
                };
            }
            let name = format!("Take {} out", words_of(when));
            gone = fields::icon_button(ui, Icon::Close, &name).clicked();
        });
    });
    if let When::Over(number, than) | When::Under(number, than) = &*when {
        let (number, mut than) = (number.clone(), *than);
        let mut over = matches!(when, When::Over(..));
        fields::row(ui, "Is", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = size::GAP;
                let ways = ["Over", "Under"];
                let mut way = usize::from(!over);
                let half = 0.5 * (ui.available_width() - size::GAP);
                fields::dropdown(ui, &format!("Over or under {n}"), &mut way, &ways, half);
                over = way == 0;
                let typed = Typed {
                    range: -1.0e6..=1.0e6,
                    speed: 0.02,
                    ..Typed::default()
                };
                fields::number_box(ui, &format!("Than {n}"), &mut than, &typed, half);
            });
        });
        *when = if over {
            When::Over(number, than)
        } else {
            When::Under(number, than)
        };
    }
    gone
}

/// A row of so many seconds.
fn seconds(ui: &mut Ui, label: &str, value: &mut f32, most: f32) {
    fields::row(ui, label, |ui| {
        let typed = Typed {
            range: 0.0..=f64::from(most),
            speed: 0.005,
            ..Typed::default()
        }
        .unit(" s");
        fields::number_box(ui, label, value, &typed, f32::INFINITY);
    });
}

/// The card of the arrow `arrow`: whether it's to be taken away.
fn arrow_card(ui: &mut Ui, arrow: &mut Arrow, choices: &[(String, When)]) -> bool {
    let from = if arrow.from.is_empty() {
        "any state"
    } else {
        &arrow.from
    };
    let title = format!("From {from} to {}", arrow.to);
    let mut gone = false;
    fields::card(ui, &title, |ui| {
        let mut out = None;
        for (n, when) in arrow.when.iter_mut().enumerate() {
            if when_rows(ui, when, n, choices) {
                out = Some(n);
            }
        }
        if let Some(n) = out {
            arrow.when.remove(n);
        }
        let adds = if arrow.when.is_empty() {
            "When?"
        } else {
            "And only if…"
        };
        if arrow.when.len() < MOST_ASKED && widgets::dashed_button(ui, adds).clicked() {
            let is_new = |(_, own): &&(String, When)| !arrow.when.iter().any(|w| alike(w, own));
            arrow
                .when
                .extend(choices.iter().find(is_new).map(|(_, w)| w.clone()));
        }
        seconds(ui, "For at least", &mut arrow.lasting, LONGEST);
        seconds(ui, "Eases over", &mut arrow.eases, game::moves3::MOST_EASE);
        seconds(ui, "Starts at", &mut arrow.starts_at, LONGEST);
        fields::checkbox_row(ui, "Waits for its end", &mut arrow.waits);
        let mut any = arrow.from.is_empty();
        let was = any;
        fields::checkbox_row(ui, "From any state", &mut any);
        if any && !was {
            arrow.from.clear();
        }
        fields::tip_line(
            ui,
            "Looked at each tick, from the top: the first arrow that may be taken is. A right-click on it has it looked at sooner.",
        );
        gone = widgets::plain(ui, "Take it away").clicked();
    });
    gone
}

/// The card of the state `at` of `part`.
fn state_card(ui: &mut Ui, part: &mut Part, at: usize, known: Option<&Known3>) {
    let title = part.states[at].name.clone();
    fields::card(ui, &title, |ui| {
        state_name(ui, part, at);
        let names = known.into_iter().flat_map(Known3::all_names);
        let names: Vec<(String, String)> = names.map(|n| (n.into(), n.into())).collect();
        let state = &mut part.states[at];
        file_row_or(ui, "Plays", &mut state.plays, &names, "Nothing");
        fields::row(ui, "Speed", |ui| {
            let ends = game::moves3::SPEEDS;
            let typed = Typed {
                range: f64::from(ends[0])..=f64::from(ends[1]),
                speed: 0.01,
                ..Typed::default()
            };
            fields::number_box(ui, "Speed", &mut state.speed, &typed, f32::INFINITY);
        });
        let mut breaks = !state.whole;
        fields::checkbox_row(ui, "May be broken off", &mut breaks);
        state.whole = !breaks;
        let tip = "By an arrow out of it. Code always may.";
        fields::tip_line(ui, tip);
        let name = state.name.clone();
        let starts = part.first().is_some_and(|first| first.name == name);
        if !starts && widgets::plain(ui, "Start here").clicked() {
            part.starts = name;
        }
    });
}

/// The cards of what's `picked` of `states`: an arrow and the state it goes to, or
/// a state.
pub(super) fn page_cards(
    ui: &mut Ui,
    states: &mut States,
    picked: &mut Picked,
    known: Option<&Known3>,
    own: &[(String, bool)],
) {
    match *picked {
        Picked::Arrow(n, at) => {
            let choices = choices(states, own);
            let arrow = states.parts.get_mut(n).and_then(|p| p.arrows.get_mut(at));
            let Some(arrow) = arrow else {
                *picked = Picked::Nothing;
                return;
            };
            let to = arrow.to.clone();
            let gone = arrow_card(ui, arrow, &choices);
            ui.add_space(size::CARD_GAP);
            let part = &mut states.parts[n];
            if let Some(to) = part.states.iter().position(|state| state.name == to) {
                state_card(ui, part, to, known);
            }
            if gone {
                states.parts[n].arrows.remove(at);
                *picked = Picked::Nothing;
            }
        }
        Picked::State(n, at) => {
            let part = states.parts.get_mut(n);
            let Some(part) = part.filter(|part| at < part.states.len()) else {
                *picked = Picked::Nothing;
                return;
            };
            state_card(ui, part, at, known);
        }
        Picked::Nothing => {
            fields::card(ui, "States", |ui| {
                widgets::sentence(
                    ui,
                    "Click a state or an arrow. Pull the dot at a state's side to another to join them, or to nothing for a new one.",
                );
            });
        }
    }
    ui.add_space(size::CARD_GAP);
}
