//! Time along a ruler with things on it: lanes one under another, each with
//! marks at a time or spells from one to another, dragged and picked; the time
//! shown; and the ends of the part that's used.

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use super::widgets;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

/// How high the ruler and a lane are, and how wide the lanes' names.
const RULER_H: f32 = 26.0;
const LANE_H: f32 = 26.0;
const ROW_H: f32 = 16.0;
const NAME_W: f32 = 96.0;
/// How far apart the ruler's numbers are at least.
const APART: f32 = 56.0;
/// Seconds between them.
const STEPS: [f32; 12] = [
    0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0, 600.0,
];
/// Room after its end, a share of how long it is.
const AFTER: f32 = 0.05;
/// How near another a mark is drawn to it, in points.
const DRAWN_TO: f32 = 5.0;
/// The least of it that may be used, in seconds.
const LEAST_USED: f32 = 0.02;
/// Half a mark, and how much of a spell's end takes hold of it.
const MARK: f32 = 5.0;
const GRIP: f32 = 4.0;

/// Something on a lane.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mark {
    /// When it is, in seconds.
    pub(crate) from: f32,
    /// Until when, for a spell.
    pub(crate) to: Option<f32>,
    /// What's written by it.
    pub(crate) words: String,
    pub(crate) ink: Color32,
    pub(crate) picked: bool,
    /// It's only shown: nothing's done to it.
    pub(crate) still: bool,
    /// Which of its lane's rows it's on.
    pub(crate) row: usize,
}

/// One row of them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Lane {
    pub(crate) name: &'static str,
    /// What its + adds, if it has one.
    pub(crate) adds: Option<&'static str>,
    pub(crate) marks: Vec<Mark>,
    /// What it says with none.
    pub(crate) empty: &'static str,
    /// How many rows its marks are on, one under another, so that none hides
    /// another: 0 and 1 are one.
    pub(crate) rows: usize,
}

impl Lane {
    fn high(&self) -> f32 {
        let gaps = LANE_H - ROW_H;
        LANE_H.max(self.rows as f32 * ROW_H + gaps)
    }
}

/// A timeline as it's now.
pub(crate) struct Timeline<'a> {
    /// How long it is, in seconds.
    pub(crate) long: f32,
    /// The time shown.
    pub(crate) at: f32,
    /// From when to when it's used, if that's dragged.
    pub(crate) part: Option<[f32; 2]>,
    pub(crate) lanes: &'a [Lane],
}

/// What was asked of it: a lane and a mark by where they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Asked {
    /// To show a time.
    Goes(f32),
    /// To use another part.
    Uses([f32; 2]),
    /// To add one on a lane, at the time shown.
    Adds(usize),
    Picks(usize, usize),
    /// To put one at a time.
    Moves(usize, usize, f32),
    /// To have a spell go from one time to another.
    Stretches(usize, usize, [f32; 2]),
    Copies(usize, usize),
    Deletes(usize, usize),
}

/// How high one with `lanes` is.
pub(crate) fn high(lanes: &[Lane]) -> f32 {
    RULER_H + lanes.iter().map(Lane::high).sum::<f32>()
}

/// Where seconds are across the window.
#[derive(Clone, Copy)]
struct Across {
    line: Rect,
    seconds: f32,
}

impl Across {
    fn x(&self, at: f32) -> f32 {
        self.line.left() + at / self.seconds * self.line.width()
    }

    fn time(&self, x: f32) -> f32 {
        (x - self.line.left()) / self.line.width() * self.seconds
    }
}

/// `at`, drawn to the nearest of `others` if it's near, and to a thousandth of a
/// second.
fn drawn_to(at: f32, others: &[f32], across: &Across) -> f32 {
    let far = |other: f32| (across.x(other) - across.x(at)).abs();
    let near = others.iter().copied().filter(|o| far(*o) <= DRAWN_TO);
    let near = near.min_by(|a, b| far(*a).total_cmp(&far(*b)));
    near.unwrap_or((at * 1_000.0).round() / 1_000.0)
}

/// The time a drag of `response` has brought what was at `was` to.
fn dragged(ui: &Ui, response: &egui::Response, was: f32, across: &Across) -> Option<f32> {
    let kept = response.id.with("kept");
    if !response.dragged() {
        ui.data_mut(|d| d.remove::<f32>(kept));
        return None;
    }
    // From where it was taken hold of, so a slow drag isn't lost to where it's
    // drawn to.
    let from = ui.input(|i| i.pointer.press_origin())?;
    let to = response.interact_pointer_pos()?;
    let first = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(kept, || was));
    Some(first + (to.x - from.x) / across.line.width() * across.seconds)
}

/// Draws `timeline` over `area`: what was asked of it.
pub(crate) fn timeline(ui: &mut Ui, area: Rect, timeline: &Timeline<'_>) -> Option<Asked> {
    let long = timeline.long.max(1.0e-3);
    let line = Rect::from_min_max(
        area.min + vec2(NAME_W, 0.0),
        area.max - vec2(size::GAP, 0.0),
    );
    let across = Across {
        line,
        seconds: long * (1.0 + AFTER),
    };
    let mut asked = None;
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 0.0, colour::PANEL);
    let ruler = Rect::from_min_size(line.min, vec2(line.width(), RULER_H));
    painter.rect_filled(ruler, 0.0, colour::CARD);
    ticks(ui, &painter, ruler, &across);
    let scrub = ui.interact(ruler, ui.id().with("timeline"), Sense::click_and_drag());
    #[cfg(test)]
    super::test_window::note(&scrub, "Time");
    if let Some(to) = scrub.interact_pointer_pos() {
        asked = Some(Asked::Goes(across.time(to.x).clamp(0.0, long)));
    }
    // What a mark is drawn to: the others, the part's ends and the time shown.
    let all: Vec<(usize, usize, f32)> = timeline
        .lanes
        .iter()
        .enumerate()
        .filter(|(_, lane)| lane.marks.iter().any(|mark| !mark.still))
        .flat_map(|(l, lane)| {
            let marks = lane.marks.iter().enumerate();
            marks.flat_map(move |(n, mark)| {
                let times = [Some(mark.from), mark.to];
                times.into_iter().flatten().map(move |t| (l, n, t))
            })
        })
        .collect();
    let ends = timeline.part.unwrap_or([0.0, long]);
    let others = |lane: usize, n: usize| -> Vec<f32> {
        let marks = all.iter().filter(|(l, m, _)| (*l, *m) != (lane, n));
        let marks = marks.map(|(_, _, at)| *at);
        marks.chain(ends).chain([timeline.at]).collect()
    };
    let mut top = area.top() + RULER_H;
    for (l, lane) in timeline.lanes.iter().enumerate() {
        let row = Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), lane.high()));
        top = row.bottom();
        painter.hline(
            row.x_range(),
            row.top(),
            Stroke::new(size::LINE, colour::LINE),
        );
        let name = Rect::from_min_max(
            row.min + vec2(size::ROW_PAD, 0.0),
            pos2(line.left(), row.bottom()),
        );
        let ink = colour::TEXT_BODY;
        widgets::words(ui, name, Align2::LEFT_CENTER, lane.name, text::small(), ink);
        if let Some(adds) = lane.adds {
            let spot = pos2(line.left() - 14.0, row.center().y);
            let plus = Rect::from_center_size(spot, vec2(size::FIELD_H, size::FIELD_H));
            let response = ui
                .interact(plus, ui.id().with(("adds", l)), Sense::click())
                .on_hover_text(adds);
            #[cfg(test)]
            super::test_window::note(&response, adds);
            let ink = if response.hovered() {
                colour::TEXT_PRIMARY
            } else {
                colour::TEXT_META
            };
            let icon = Rect::from_center_size(spot, vec2(10.0, 10.0));
            icons::icon(&painter, icon, Icon::Plus, ink);
            if response.clicked() {
                asked = Some(Asked::Adds(l));
            }
        }
        if lane.marks.is_empty() && !lane.empty.is_empty() {
            let words = Rect::from_min_max(pos2(across.x(ends[0]) + size::GAP, row.top()), row.max);
            let (font, ink) = (text::small(), colour::TEXT_FAINT);
            widgets::words_cut(ui, words, Align2::LEFT_CENTER, lane.empty, font, ink);
        }
        for (n, mark) in lane.marks.iter().enumerate() {
            let next = lane.marks.iter().filter(|m| m.row == mark.row);
            let next = next.map(|m| m.from).filter(|t| *t > mark.from);
            let room = next.fold(across.seconds, f32::min);
            let half = 0.5 * lane.rows.max(1) as f32 * ROW_H;
            let top = row.center().y - half + mark.row as f32 * ROW_H;
            let spot = Spot {
                row: Rect::from_x_y_ranges(row.x_range(), top..=top + ROW_H),
                across,
                ends: room,
            };
            if let Some(did) = spot.mark(ui, (l, n), mark, &others) {
                asked = Some(did);
            }
        }
    }
    if let Some(part) = timeline.part {
        let shade = Color32::from_black_alpha(0x70);
        let body = Rect::from_min_max(pos2(line.left(), ruler.bottom()), area.max);
        let [from, to] = part.map(|at| across.x(at));
        for [a, b] in [[body.left(), from], [to, body.right()]] {
            let out = Rect::from_x_y_ranges(a..=b.max(a), body.y_range());
            painter.rect_filled(out, 0.0, shade);
        }
        for (n, name) in ["Starts", "Ends"].into_iter().enumerate() {
            let was = part[n];
            let flag = flag(
                ui,
                &painter,
                across.x(was),
                ruler,
                area.bottom(),
                name,
                n == 1,
            );
            if let Some(at) = dragged(ui, &flag, was, &across) {
                let marks: Vec<f32> = all.iter().map(|(_, _, at)| *at).collect();
                let at = drawn_to(at, &marks, &across);
                let mut now = part;
                now[n] = if n == 0 {
                    at.clamp(0.0, (part[1] - LEAST_USED).max(0.0))
                } else {
                    at.clamp(part[0] + LEAST_USED, long)
                };
                asked = Some(Asked::Uses(now));
            }
        }
    }
    let x = across.x(timeline.at);
    let ink = Stroke::new(1.5, colour::TEXT_EMPHASIS);
    painter.vline(x, ruler.bottom() - 6.0..=area.bottom(), ink);
    painter.circle_filled(pos2(x, ruler.bottom() - 6.0), 4.0, colour::ACCENT);
    asked
}

/// The ruler's numbers, and a tick for each.
fn ticks(ui: &Ui, painter: &egui::Painter, ruler: Rect, across: &Across) {
    let fits = |step: &&f32| across.x(**step) - across.x(0.0) >= APART;
    let step = STEPS.iter().find(fits).copied().unwrap_or(STEPS[11]);
    let count = (across.seconds / step) as usize;
    for n in 0..=count {
        let at = n as f32 * step;
        let x = across.x(at);
        let foot = ruler.bottom();
        let line = Stroke::new(size::LINE, colour::STRONG_LINE);
        painter.vline(x, foot - 7.0..=foot, line);
        let words = if step < 0.1 {
            format!("{at:.2}")
        } else if step < 1.0 {
            format!("{at:.1}")
        } else {
            format!("{at:.0}")
        };
        if x + 24.0 > ruler.right() {
            continue;
        }
        let room = Rect::from_min_size(pos2(x + 3.0, ruler.top()), vec2(APART, 14.0));
        let (font, ink) = (text::small(), colour::TEXT_META);
        widgets::words(ui, room, Align2::LEFT_CENTER, &words, font, ink);
    }
}

/// One end of the part that's used: its line down to `foot`, and the flag it's
/// dragged by.
fn flag(
    ui: &Ui,
    painter: &egui::Painter,
    x: f32,
    ruler: Rect,
    foot: f32,
    name: &str,
    is_left: bool,
) -> egui::Response {
    let gold = colour::KIND_SKELETON;
    painter.vline(x, ruler.bottom() - 13.0..=foot, Stroke::new(1.5, gold));
    let wide = widgets::width_of(ui, name, text::small()) + 8.0;
    let left = if is_left { x - wide } else { x };
    let spot = Rect::from_min_size(pos2(left, ruler.bottom() - 13.0), vec2(wide, 13.0));
    painter.rect_filled(spot, 2.0, gold);
    let ink = colour::ON_ACCENT;
    widgets::words(ui, spot, Align2::CENTER_CENTER, name, text::small(), ink);
    let response = ui
        .interact(spot, ui.id().with(("part", name)), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    #[cfg(test)]
    super::test_window::note(&response, name);
    response
}

/// Where a mark is.
struct Spot {
    row: Rect,
    across: Across,
    /// Where the next one on its lane starts, in seconds.
    ends: f32,
}

impl Spot {
    fn mark(
        &self,
        ui: &Ui,
        (l, n): (usize, usize),
        mark: &Mark,
        others: &dyn Fn(usize, usize) -> Vec<f32>,
    ) -> Option<Asked> {
        let across = &self.across;
        let middle = self.row.center().y;
        let x = across.x(mark.from);
        let painter = ui.painter().with_clip_rect(self.row.expand(2.0));
        let ring = Stroke::new(1.5, colour::ACCENT);
        let whole = match mark.to {
            Some(to) => {
                let spell = Rect::from_x_y_ranges(
                    x..=across.x(to).max(x + 3.0),
                    self.row.top() + 1.0..=self.row.bottom() - 1.0,
                );
                painter.rect_filled(spell, 2.0, mark.ink);
                if mark.picked {
                    let inside = egui::StrokeKind::Outside;
                    painter.rect_stroke(spell, 2.0, ring, inside);
                }
                let words = spell.shrink2(vec2(5.0, 0.0));
                let (font, ink) = (text::small(), colour::TEXT_EMPHASIS);
                if words.width() > 12.0 {
                    widgets::words_cut(ui, words, Align2::LEFT_CENTER, &mark.words, font, ink);
                }
                spell
            }
            None => {
                let at = pos2(x, middle);
                let small = if mark.still { 0.6 } else { 1.0 };
                diamond(&painter, at, MARK * small, mark.ink);
                if mark.picked {
                    let points = corners(at, MARK + 3.0);
                    painter.add(egui::Shape::closed_line(points.to_vec(), ring));
                }
                let left = x + MARK + 5.0;
                let room = Rect::from_x_y_ranges(
                    left..=(across.x(self.ends) - MARK - 3.0).max(left),
                    self.row.y_range(),
                );
                let ink = colour::TEXT_BODY;
                if !mark.words.is_empty() && room.width() > 12.0 {
                    let font = text::small();
                    widgets::words_cut(ui, room, Align2::LEFT_CENTER, &mark.words, font, ink);
                }
                Rect::from_center_size(at, vec2(4.0 * MARK, self.row.height()))
            }
        };
        if mark.still {
            return None;
        }
        let id = ui.id().with(("mark", l, n));
        let response = ui
            .interact(whole, id, Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(&mark.words);
        #[cfg(test)]
        super::test_window::note(&response, &format!("{} {n}", mark.words));
        let mut asked = None;
        let to = dragged(ui, &response, mark.from, across);
        if response.clicked() || response.drag_started() {
            asked = Some(Asked::Picks(l, n));
        } else if let Some(at) = to {
            let long = mark.to.map_or(0.0, |to| to - mark.from);
            let at = drawn_to(at.max(0.0), &others(l, n), across);
            let most = across.seconds / (1.0 + AFTER) - long;
            asked = Some(Asked::Moves(l, n, at.min(most).max(0.0)));
        }
        if let Some(to) = mark.to {
            for (which, at) in [mark.from, to].into_iter().enumerate() {
                let spot = pos2(across.x(at), middle);
                let grip = Rect::from_center_size(spot, vec2(2.0 * GRIP, whole.height()));
                let end = ui
                    .interact(grip, id.with(which), Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                #[cfg(test)]
                super::test_window::note(&end, &format!("{} {n} {which}", mark.words));
                if let Some(at) = dragged(ui, &end, at, across) {
                    let at = drawn_to(at.max(0.0), &others(l, n), across);
                    let spell = if which == 0 {
                        [at.min(to), to]
                    } else {
                        [mark.from, at.max(mark.from)]
                    };
                    asked = Some(Asked::Stretches(l, n, spell));
                }
            }
        }
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Duplicate", "").clicked() {
                asked = Some(Asked::Copies(l, n));
                ui.close();
            }
            if widgets::menu_row(ui, "Delete", "Delete").clicked() {
                asked = Some(Asked::Deletes(l, n));
                ui.close();
            }
        });
        asked
    }
}

fn corners(at: Pos2, half: f32) -> [Pos2; 4] {
    [
        at + vec2(0.0, -half),
        at + vec2(half, 0.0),
        at + vec2(0.0, half),
        at + vec2(-half, 0.0),
    ]
}

fn diamond(painter: &egui::Painter, at: Pos2, half: f32, ink: Color32) {
    let points = corners(at, half).to_vec();
    painter.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, press, release};
    use eframe::egui::Event;

    fn lanes() -> [Lane; 2] {
        let mark = |from: f32, to: Option<f32>, words: &str| Mark {
            from,
            to,
            words: words.into(),
            ink: Color32::WHITE,
            picked: false,
            still: false,
            row: 0,
        };
        [
            Lane {
                name: "Feet",
                adds: Some("Add a foot"),
                marks: vec![mark(0.2, Some(0.5), "Left")],
                rows: 3,
                ..Lane::default()
            },
            Lane {
                name: "Moments",
                marks: vec![mark(0.8, None, "Dust")],
                ..Lane::default()
            },
        ]
    }

    /// What's asked as the part called `name` is pressed, dragged `by` and let
    /// go, a frame each.
    fn drag(name: &str, by: f32) -> Vec<Asked> {
        let mut window = Window::new();
        let lanes = lanes();
        let mut asked = Vec::new();
        let mut draw = |window: &mut Window, events| {
            window.frame(events, |ui| {
                let shown = Timeline {
                    long: 1.0,
                    at: 0.1,
                    part: Some([0.0, 1.0]),
                    lanes: &lanes,
                };
                let area = Rect::from_min_size(Pos2::ZERO, vec2(600.0, high(&lanes)));
                asked.extend(timeline(ui, area, &shown));
            });
        };
        draw(&mut window, vec![]);
        let at = window.find(name).center();
        draw(&mut window, press(at));
        if by != 0.0 {
            for share in [0.5, 1.0] {
                let to = at + vec2(by * share, 0.0);
                draw(&mut window, vec![Event::PointerMoved(to)]);
            }
        }
        draw(&mut window, release(at + vec2(by, 0.0)));
        asked
    }

    /// How many points a tenth of a second is.
    const TENTH: f32 = (600.0 - NAME_W - size::GAP) / (1.0 + AFTER) / 10.0;

    #[test]
    fn a_drag_along_its_ruler_shows_that_time() {
        let asked = drag("Time", TENTH);
        let middle = 0.5 * (1.0 + AFTER);
        let near = |asked: Option<&Asked>, to: f32| matches!(asked, Some(Asked::Goes(at)) if (at - to).abs() < 1.0e-3);
        assert!(near(asked.first(), middle), "{asked:?}");
        assert!(near(asked.last(), middle + 0.1), "{asked:?}");
    }

    #[test]
    fn a_mark_is_picked_moved_and_drawn_to_whats_near() {
        assert_eq!(drag("Dust 0", 0.0), [Asked::Picks(1, 0)]);
        let asked = drag("Dust 0", -2.0 * TENTH);
        assert!(asked.contains(&Asked::Picks(1, 0)), "{asked:?}");
        let Some(Asked::Moves(1, 0, at)) = asked.last() else {
            panic!("{asked:?}");
        };
        assert!((at - 0.6).abs() < 2.0e-3, "{at}");
        // Near where the foot lifts, it goes there.
        let asked = drag("Dust 0", -3.0 * TENTH + 3.0);
        assert_eq!(asked.last(), Some(&Asked::Moves(1, 0, 0.5)));
    }

    #[test]
    fn a_spell_goes_whole_or_by_its_ends_and_the_part_used_by_its_flags() {
        let asked = drag("Left 0", TENTH);
        assert!(matches!(asked.last(), Some(Asked::Moves(0, 0, at)) if (at - 0.3).abs() < 2e-3));
        let asked = drag("Left 0 1", TENTH);
        let long = |asked: &Asked| match asked {
            Asked::Stretches(0, 0, [from, to]) => Some((*from, (to * 100.0).round())),
            _ => None,
        };
        assert_eq!(asked.last().and_then(long), Some((0.2, 60.0)), "{asked:?}");
        let asked = drag("Ends", -4.0 * TENTH);
        assert!(matches!(asked.last(), Some(Asked::Uses([0.0, to])) if (to - 0.6).abs() < 2e-3));
        // Never past the other end.
        let asked = drag("Starts", 40.0 * TENTH);
        assert_eq!(asked.last(), Some(&Asked::Uses([1.0 - LEAST_USED, 1.0])));
        assert_eq!(drag("Add a foot", 0.0), [Asked::Adds(0)]);
    }
}
