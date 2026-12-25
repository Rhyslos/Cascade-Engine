//! The settings of an effect's cards for what becomes of its particles, in
//! Properties and in short on the cards: Size over life, Hits the ground,
//! Starts another and Trail.

use super::effects_tab::short;
use super::moment_page::file;
use crate::ui::fields::{self, Number};
use crate::ui::theme::size;
use crate::ui::widgets;
use eframe::egui::Ui;
use game::effects::{self, Another, Effect, Emitter, Hits, SizeOverLife, Then, Trail, When};

/// A card in short: its lines, each a name and what it's set to.
type Lines = Vec<(&'static str, String)>;

/// A share as a percentage box, up to `most` times.
fn percent(ui: &mut Ui, name: &str, label: &str, share: &mut f32, most: f32) {
    let mut shown = *share * 100.0;
    let number = Number::whole(0.0, f64::from(most) * 100.0).unit("%");
    fields::row(ui, name, |ui| {
        if fields::number_box(ui, label, &mut shown, &number, f32::INFINITY).changed() {
            *share = (shown / 100.0).clamp(0.0, most);
        }
    });
}

/// `share` in words.
fn said(share: f32) -> String {
    format!("{}%", short(share * 100.0))
}

/// Size over life in short.
pub(super) fn size_summary(grows: &SizeOverLife) -> Lines {
    let words = match grows.from == grows.to {
        true => said(grows.from),
        false => format!("{} to {}", said(grows.from), said(grows.to)),
    };
    vec![("Size", words)]
}

/// Size over life's settings.
pub(super) fn size_over_life(ui: &mut Ui, grows: &mut SizeOverLife) {
    fields::card(ui, "Size over life", |ui| {
        percent(
            ui,
            "At first",
            "Size at first",
            &mut grows.from,
            effects::MOST_GROWN,
        );
        percent(
            ui,
            "At the end",
            "Size at the end",
            &mut grows.to,
            effects::MOST_GROWN,
        );
        fields::tip_line(
            ui,
            "How big each is as it starts and as it ends, next to the size it starts at. Sparks shrink away to 0%; smoke grows.",
        );
    });
}

/// Hits the ground in short.
pub(super) fn hits_summary(hits: &Hits) -> Lines {
    let then = match (hits.on, hits.then) {
        (false, _) => "nothing".to_string(),
        (true, Then::Bounces) => format!("bounces, {} back", said(hits.back)),
        (true, Then::Stays) => "stays there".to_string(),
        (true, Then::Goes) => "goes".to_string(),
    };
    vec![(if hits.on { "Then" } else { "Hits" }, then)]
}

/// Hits the ground's settings.
pub(super) fn hits(ui: &mut Ui, hits: &mut Hits, layer_names: &[String]) {
    fields::card(ui, "Hits the ground", |ui| {
        fields::row(ui, "Hits", |ui| {
            widgets::segmented(
                ui,
                "Hits",
                &mut hits.on,
                &[(false, "Nothing"), (true, "Ground")],
            );
        });
        if hits.on {
            fields::row(ui, "Then", |ui| {
                let choices = [
                    (Then::Bounces, "Bounces"),
                    (Then::Stays, "Stays"),
                    (Then::Goes, "Goes"),
                ];
                widgets::segmented(ui, "Then", &mut hits.then, &choices);
            });
            if hits.then == Then::Bounces {
                percent(ui, "Bounces back", "Bounces back", &mut hits.back, 1.0);
                percent(ui, "Slides on", "Slides on", &mut hits.slides, 1.0);
            }
            fields::row(ui, "On layers", |ui| {
                fields::layers(ui, &mut hits.layers, layer_names)
            });
        }
        fields::tip_line(
            ui,
            "Only what blocks a walker counts: ground, walls and one-way platforms. Off at first, as it costs a little for each particle.",
        );
    });
}

/// Starts another in short.
pub(super) fn another_summary(another: &Another) -> Lines {
    let when = match another.when {
        When::Never => "never",
        When::Starts => "each starts",
        When::Hits => "it hits something",
        When::Ends => "each ends",
    };
    vec![("When", when.to_string())]
}

/// What's wrong with the effect an emitter's particles start, `started` as
/// its file has it, in words.
pub(super) fn another_trouble(emitter: &Emitter, started: Option<&Effect>) -> Option<&'static str> {
    let another = &emitter.another;
    if another.when == When::Never {
        None
    } else if another.effect.is_empty() {
        Some("Starts another has no effect chosen yet: choose one, or set When to Never.")
    } else if started.is_none() {
        Some(
            "the effect Starts another plays is gone from the project or can't be read: choose another.",
        )
    } else if started.is_some_and(Effect::repeats) {
        Some(
            "the effect Starts another plays goes on for ever, so it isn't started: choose one whose Burst is Once.",
        )
    } else if another.when == When::Hits && !emitter.hits.on {
        Some("Starts another waits for a hit, and Hits the ground is off: turn it on.")
    } else {
        None
    }
}

/// Starts another's settings, choosing from `files` (each its key and name).
pub(super) fn another(
    ui: &mut Ui,
    emitter: &mut Emitter,
    files: &[(String, String)],
    started: Option<&Effect>,
) {
    fields::card(ui, "Starts another", |ui| {
        let another = &mut emitter.another;
        fields::row(ui, "When", |ui| {
            let whens = [When::Never, When::Starts, When::Hits, When::Ends];
            let words = ["Never", "Each starts", "Each hits something", "Each ends"];
            let mut chosen = whens.iter().position(|w| *w == another.when).unwrap_or(0);
            if fields::dropdown(ui, "When", &mut chosen, &words, f32::INFINITY) {
                another.when = whens[chosen];
            }
        });
        if another.when != When::Never {
            file(ui, "Effect", &mut another.effect, files);
            percent(ui, "How often", "How often", &mut another.often, 1.0);
        }
        // One just chosen is read by the next frame.
        if let Some(words) = another_trouble(emitter, started) {
            let mut said = words.to_string();
            said[..1].make_ascii_uppercase();
            widgets::sentence(ui, &said);
            ui.add_space(size::GAP / 2.0);
        }
        fields::tip_line(
            ui,
            "A spark where it lands, a puff where a bubble pops. One started this way can't start more, so it never runs away.",
        );
    });
}

/// Trail in short.
pub(super) fn trail_summary(trail: &Trail) -> Lines {
    vec![match trail.lasts > 0.0 {
        true => ("Lasts", format!("{} s", short(trail.lasts))),
        false => ("Trail", "off".to_string()),
    }]
}

/// Trail's settings.
pub(super) fn trail(ui: &mut Ui, trail: &mut Trail) {
    fields::card(ui, "Trail", |ui| {
        let mut on = trail.lasts > 0.0;
        fields::row(ui, "Trail", |ui| {
            if widgets::segmented(ui, "Trail", &mut on, &[(false, "Off"), (true, "On")]) {
                trail.lasts = if on { 0.3 } else { 0.0 };
            }
        });
        if on {
            fields::row(ui, "Lasts", |ui| {
                let number = Number {
                    range: 0.02..=f64::from(effects::LONGEST_TRAIL),
                    decimals: 2,
                    speed: 0.01,
                    ..Number::default()
                }
                .unit(" s");
                fields::number_box(ui, "Lasts", &mut trail.lasts, &number, f32::INFINITY);
            });
            fields::row(ui, "Narrows", |ui| {
                let mut chosen = usize::from(!trail.narrows);
                let words = ["To nothing", "Not at all"];
                if fields::dropdown(ui, "Narrows", &mut chosen, &words, f32::INFINITY) {
                    trail.narrows = chosen == 0;
                }
            });
            fields::row(ui, "Colour", |ui| {
                let mut chosen = usize::from(trail.colour.is_some());
                let words = ["As the particle", "Its own"];
                if fields::dropdown(ui, "Colour", &mut chosen, &words, f32::INFINITY) {
                    trail.colour = (chosen == 1).then_some([1.0, 1.0, 1.0, 0.6]);
                }
            });
            if let Some(colour) = &mut trail.colour {
                fields::row(ui, "", |ui| {
                    fields::colour_box(ui, "Trail's colour", colour, false);
                });
            }
        }
        fields::tip_line(ui, "A soft streak behind each particle, where it has been.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_keeps_another_from_starting_is_said() {
        let mut effect = Effect::default();
        let once = Effect::default();
        let emitter = &mut effect.emitters[0];
        assert_eq!(another_trouble(emitter, None), None, "off, nothing's wrong");
        emitter.another.when = When::Hits;
        let says = |e: &Emitter, s: Option<&Effect>| another_trouble(e, s).unwrap_or("fine");
        assert!(says(emitter, None).contains("no effect chosen"));
        emitter.another.effect = "k1".into();
        assert!(says(emitter, None).contains("gone"));
        assert!(says(emitter, Some(&once)).contains("Hits the ground is off"));
        emitter.hits.on = true;
        assert_eq!(says(emitter, Some(&once)), "fine");
        let mut always = once.clone();
        always.emitters[0].burst.every = Some(1.0);
        assert!(says(emitter, Some(&always)).contains("for ever"));
    }
}
