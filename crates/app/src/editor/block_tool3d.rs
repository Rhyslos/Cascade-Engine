//! Drawing a 3D level out of blocks: a floor dragged on the ground, on a wall or on
//! another block, how high it is by the mouse's way up or down, and a click. It's
//! added, or taken out of the block it's drawn on.

use super::Editor;
use super::handles3d::{plain, stepped, words_at};
use super::view3d::{View3, line3};
use super::walls3d::NewWalls;
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::colour;
use crate::ui::tool_bar::{self, NamedButton};
use crate::ui::widgets;
use blocks::Block;
use eframe::egui::{self, PointerButton, Pos2, Rect, vec2};
use game::in3d::{In3d, Is3, Place3, SIZES, Shape3, Turn3, V3, along, cross, dot};
use game::solid3::Collider3;
use game::world::EntityId;

/// What's drawn out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Makes {
    #[default]
    Box,
    Walls,
    Room,
    Stairs,
    Ramp,
    Round,
}

impl Makes {
    const ALL: [(Self, Icon, &'static str, &'static str); 6] = [
        (
            Self::Box,
            Icon::Cube,
            "Box",
            "Drag its floor, then say how high",
        ),
        (
            Self::Walls,
            Icon::Walls,
            "Walls",
            "Click each corner: they're joined by a piece of their own",
        ),
        (
            Self::Room,
            Icon::Room,
            "Room",
            "Four walls and a floor, open on top",
        ),
        (
            Self::Stairs,
            Icon::Stairs,
            "Stairs",
            "They go up the way you drag",
        ),
        (
            Self::Ramp,
            Icon::Ramp,
            "Ramp",
            "It goes up the way you drag",
        ),
        (Self::Round, Icon::Pillar, "Round", "A pillar"),
    ];

    /// What a new one's called.
    fn name(self) -> &'static str {
        match self {
            Self::Box => "Block",
            Self::Walls => "Walls",
            Self::Room => "Room",
            Self::Stairs => "Stairs",
            Self::Ramp => "Ramp",
            Self::Round => "Pillar",
        }
    }
}

/// The flat place something's drawn on: a point of it, its right and up, the way out
/// of it, and whose it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sheet {
    at: V3,
    pub(super) right: V3,
    pub(super) up: V3,
    out: V3,
    whose: Option<EntityId>,
}

/// How far drawing one out has come.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Stage {
    /// Not begun.
    #[default]
    Ready,
    /// The button's held: from a corner of its floor to the other.
    Floor(Sheet, [[f32; 2]; 2]),
    /// It's let go: how high it is, and where the mouse was as that began.
    High(Sheet, [[f32; 2]; 2], f32, Pos2),
}

/// The Block tool, and how what's drawn next is.
#[derive(Debug, Clone)]
pub(super) struct BlockTool {
    pub(super) on: bool,
    makes: Makes,
    cuts: bool,
    /// The material it's made of, by its file's key.
    pub(super) material: String,
    /// How thick walls are, a room's too, and how high each of the stairs' steps.
    pub(super) walls: f32,
    steps: f32,
    stage: Stage,
    pub(super) new_walls: NewWalls,
}

impl Default for BlockTool {
    fn default() -> Self {
        Self {
            on: false,
            makes: Makes::Box,
            cuts: false,
            material: String::new(),
            walls: 0.2,
            steps: 0.25,
            stage: Stage::Ready,
            new_walls: NewWalls::default(),
        }
    }
}

impl Sheet {
    /// The flat place through `at` turned `out`: its middle's the place on it nearest
    /// the level's, so what's drawn lies on the level's own grid.
    pub(super) fn new(at: V3, out: V3, whose: Option<EntityId>) -> Self {
        let up = if out[1].abs() > 0.999 {
            [0.0, 0.0, 1.0]
        } else {
            unit(along([0.0, 1.0, 0.0], out, -out[1]))
        };
        let right = if out[1].abs() > 0.999 {
            [1.0, 0.0, 0.0]
        } else {
            unit(cross(up, out))
        };
        // To a tenth of a millimetre: where a line met it is off by a hair.
        let far = (dot(out, at) * 1.0e4).round() / 1.0e4;
        Self {
            at: out.map(|v| v * far + 0.0),
            right,
            up,
            out,
            whose,
        }
    }

    pub(super) fn on(&self, at: V3) -> [f32; 2] {
        let by = along(at, self.at, -1.0);
        [dot(by, self.right), dot(by, self.up)]
    }

    pub(super) fn point(&self, [x, y]: [f32; 2], high: f32) -> V3 {
        let on = along(along(self.at, self.right, x), self.up, y);
        along(on, self.out, high)
    }

    /// Where the line `from` one place on `way` crosses it.
    pub(super) fn crossed(&self, (from, way): (V3, V3)) -> Option<V3> {
        let falls = dot(self.out, way);
        let far = dot(self.out, along(self.at, from, -1.0)) / falls;
        (falls.abs() > 1.0e-5 && far > 0.0 && far < 2_000.0).then(|| along(from, way, far))
    }
}

fn unit(v: V3) -> V3 {
    let long = dot(v, v).sqrt().max(1.0e-12);
    v.map(|n| n / long)
}

/// Where what's drawn from one corner to the other on `sheet`, from `low` to `high` out
/// of it, stands, and how big it is.
fn stands(
    sheet: &Sheet,
    [a, b]: [[f32; 2]; 2],
    [low, high]: [f32; 2],
    makes: Makes,
) -> (Place3, V3) {
    let least = [0, 1].map(|n| a[n].min(b[n]));
    let most = [0, 1].map(|n| a[n].max(b[n]));
    let middle = [0, 1].map(|n| 0.5 * (least[n] + most[n]));
    let [w, d] = [0, 1].map(|n| most[n] - least[n]);
    let deep = high - low;
    let is_wall = sheet.out[1].abs() < 0.7;
    if is_wall && makes != Makes::Round {
        // Upright, its back on the wall.
        let at = sheet.point([middle[0], least[1]], 0.5 * (low + high));
        let turn = Turn3([sheet.right, sheet.up, sheet.out]);
        return (place(at, turn), [w, d, deep]);
    }
    // Up is out of it, but under a ceiling.
    let is_under = sheet.out[1] < -0.7;
    let (up, foot) = if is_under {
        (sheet.out.map(|v| -v), high)
    } else {
        (sheet.out, low)
    };
    let at = sheet.point(middle, foot);
    let ways = [sheet.right, up, cross(sheet.right, up)];
    if matches!(makes, Makes::Stairs | Makes::Ramp) {
        // They go up the way they were drawn, the longer way.
        let by = [0, 1].map(|n| b[n] - a[n]);
        // Forward on them is up on the sheet, or down it under a ceiling.
        let along_up = dot(ways[2], sheet.up).signum() * by[1];
        let back = |v: V3| v.map(|n| -n);
        let (forward, size) = if by[0].abs() > by[1].abs() {
            (
                if by[0] < 0.0 { back(ways[0]) } else { ways[0] },
                [d, deep, w],
            )
        } else {
            (
                if along_up < 0.0 {
                    back(ways[2])
                } else {
                    ways[2]
                },
                [w, deep, d],
            )
        };
        let turn = Turn3([cross(up, forward), up, forward]);
        return (place(at, turn), size);
    }
    (place(at, Turn3(ways)), [w, deep, d])
}

/// The first of `block`'s faces the line `from` a place `way` meets from outside, and
/// how far along it: as long as `way` is, so many times.
pub(super) fn first_met(block: &Block, from: blocks::V3, way: blocks::V3) -> Option<(usize, f64)> {
    let mut first: Option<(usize, f64)> = None;
    for piece in block.pieces() {
        let three = piece.corners.map(|n| block.corners[n as usize]);
        let met = crossed(from, way, three).filter(|(_, is_out)| !is_out);
        if let Some((far, _)) = met
            && first.is_none_or(|(_, was)| far < was)
        {
            first = Some((piece.face as usize, far));
        }
    }
    first
}

/// How far from the place `from` in `block`, whose faces in threes are `pieces`, it is
/// that way out of it: none for a place that isn't in it.
fn leaves(
    block: &Block,
    pieces: &[blocks::Piece],
    from: blocks::V3,
    way: blocks::V3,
) -> Option<f64> {
    let mut first: Option<(f64, bool)> = None;
    for piece in pieces {
        let three = piece.corners.map(|n| block.corners[n as usize]);
        let Some((far, is_out)) = crossed(from, way, three) else {
            continue;
        };
        if first.is_none_or(|(was, _)| far < was) {
            first = Some((far, is_out));
        }
    }
    first.filter(|(_, is_out)| *is_out).map(|(far, _)| far)
}

/// How far along `way` the line `from` a place meets the three corners, and whether it's
/// from behind them.
fn crossed(from: blocks::V3, way: blocks::V3, three: [blocks::V3; 3]) -> Option<(f64, bool)> {
    let less = |a: blocks::V3, b: blocks::V3| [0, 1, 2].map(|n| a[n] - b[n]);
    let times = |a: blocks::V3, b: blocks::V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let over = |a: blocks::V3, b: blocks::V3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let (ab, ac) = (less(three[1], three[0]), less(three[2], three[0]));
    let out = over(ab, ac);
    let falls = times(out, way);
    let to = less(from, three[0]);
    let far = -times(out, to) / falls;
    if falls.abs() < 1.0e-12 || far <= 0.0 {
        return None;
    }
    let at = [0, 1, 2].map(|n| from[n] + way[n] * far);
    let is_in = (0..3).all(|n| {
        let (a, b) = (three[n], three[(n + 1) % 3]);
        times(over(less(b, a), less(at, a)), out) >= -1.0e-9
    });
    is_in.then_some((far, falls > 0.0))
}

fn place(at: V3, turn: Turn3) -> Place3 {
    Place3 {
        at,
        turn,
        size: 1.0,
    }
}

impl BlockTool {
    /// The shape of what's drawn, `size` big.
    fn block(&self, size: V3) -> Block {
        let size = size.map(f64::from);
        match self.makes {
            Makes::Box | Makes::Walls => Block::a_box(size),
            // A room's cut away whole, not its walls.
            Makes::Room if self.cuts => Block::a_box(size),
            Makes::Room => Block::room(size, f64::from(self.walls)),
            Makes::Stairs => Block::stairs(size, f64::from(self.steps)),
            Makes::Ramp => Block::ramp(size),
            Makes::Round => Block::round(size, 32),
        }
    }

    /// The same as an entity's shape: a plain one where there's one like it.
    fn shape(&self, size: V3) -> Shape3 {
        let mut shape = Shape3 {
            size,
            ..Shape3::default()
        };
        shape.wear(&self.material);
        match self.makes {
            Makes::Box | Makes::Walls => {}
            Makes::Ramp => shape.is = Is3::Ramp,
            Makes::Round => shape.is = Is3::Cylinder,
            Makes::Room | Makes::Stairs => {
                // One that can't be is a box, as big.
                let _ = shape.be_block(&self.block(size));
            }
        }
        shape
    }

    /// Takes it up, or puts it down.
    pub(super) fn turn(&mut self, on: bool) {
        self.on = on;
        self.stage = Stage::Ready;
        self.new_walls.stop();
    }
}

impl Editor {
    /// What's drawn on under the window point `at`: what's there, or the ground at 0.
    pub(super) fn sheet_at(&self, view: &View3, at: Pos2) -> Option<(Sheet, V3)> {
        let line = view.line(at);
        let met = self.world.met3(line.0, line.1, None);
        let sheet = match met {
            Some(met) => Sheet::new(met.at, met.out, Some(met.id)),
            None => Sheet::new([0.0; 3], [0.0, 1.0, 0.0], None),
        };
        // From under the ground there's nothing to draw on.
        let on = sheet
            .crossed(line)
            .filter(|_| met.is_some() || line.1[1] < 0.0)?;
        Some((sheet, on))
    }

    /// The mouse with the Block tool in hand. Whether it's the tool's now.
    pub(super) fn draw_blocks3(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View3,
    ) -> bool {
        if !self.block_tool.on || self.running() {
            return false;
        }
        if self.block_tool.makes == Makes::Walls {
            return self.draw_walls3(ui, response, view);
        }
        let (now, pressed, down, alt, free) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.button_pressed(PointerButton::Primary),
                i.pointer.button_down(PointerButton::Primary),
                i.modifiers.alt,
                i.modifiers.command,
            )
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.block_tool.stage == Stage::Ready {
                self.block_tool.turn(false);
            }
            self.block_tool.stage = Stage::Ready;
            return true;
        }
        let Some(now) = now else {
            return true;
        };
        let step = if free {
            0.0
        } else {
            self.snapping.steps3().step
        };
        let snapped = |on: [f32; 2]| on.map(|v| stepped(v, step));
        let is_over = response.hovered() || response.is_pointer_button_down_on();
        if is_over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        self.block_tool.stage = match self.block_tool.stage {
            Stage::Ready if pressed && is_over && !alt => match self.sheet_at(view, now) {
                Some((sheet, at)) => {
                    let corner = snapped(sheet.on(at));
                    Stage::Floor(sheet, [corner; 2])
                }
                None => Stage::Ready,
            },
            Stage::Ready => return is_over && !alt,
            Stage::Floor(sheet, [from, to]) => {
                let to = sheet
                    .crossed(view.line(now))
                    .map_or(to, |at| snapped(sheet.on(at)));
                if down {
                    Stage::Floor(sheet, [from, to])
                } else if (0..2).any(|n| (to[n] - from[n]).abs() < SIZES[0]) {
                    self.message = Some("Drag from one corner of its floor to the other".into());
                    Stage::Ready
                } else {
                    Stage::High(sheet, [from, to], 0.0, now)
                }
            }
            Stage::High(sheet, floor, _, began) => {
                let high = self.pulled_to(view, &sheet, floor[1], (began, now));
                let high = self.reaching(&sheet, floor, stepped(high, step), began.distance(now));
                if pressed && is_over {
                    self.make_block3(&sheet, floor, high);
                    Stage::Ready
                } else {
                    Stage::High(sheet, floor, high, began)
                }
            }
        };
        ui.ctx().request_repaint();
        true
    }

    /// How far out of `sheet` the mouse has pulled what's drawn, from where it `began`
    /// over the corner `on` it.
    pub(super) fn pulled_to(
        &self,
        view: &View3,
        sheet: &Sheet,
        on: [f32; 2],
        (began, now): (Pos2, Pos2),
    ) -> f32 {
        let corner = sheet.point(on, 0.0);
        let Some((_, ahead)) = view.screen_of(corner) else {
            return 0.0;
        };
        let by_pixels = (began.y - now.y) * view.units_a_point(ahead);
        // How high the line under the mouse passes the one straight out of the corner.
        let far = |at: Pos2| {
            let (from, way) = view.line(at);
            let lean = dot(way, sheet.out);
            let off = along(from, corner, -1.0);
            let under = 1.0 - lean * lean;
            (dot(off, sheet.out) - lean * dot(off, way)) / under.max(1.0e-6)
        };
        let lean = dot(view.eye.ways[2], sheet.out).abs();
        if lean > 0.85 {
            // Looked at from the front, out of it is hardly any way on the screen.
            return by_pixels;
        }
        far(now) - far(began)
    }

    /// How high it is: when it cuts, how far in, and right through until the mouse has
    /// said otherwise.
    fn reaching(&self, sheet: &Sheet, floor: [[f32; 2]; 2], high: f32, moved: f32) -> f32 {
        if !self.block_tool.cuts {
            return high;
        }
        let through = self.through3(sheet, floor);
        if moved < 6.0 || high >= 0.0 || -high >= through {
            return -through;
        }
        high
    }

    /// How far it is through what's under `floor` on `sheet`: a room's one wall, not the
    /// one across from it too.
    fn through3(&self, sheet: &Sheet, [a, b]: [[f32; 2]; 2]) -> f32 {
        let own = sheet.whose.and_then(|id| {
            let shape = self.world.in3d(id)?.shape.as_ref()?;
            Some((self.world.place3(id)?, shape.block()?))
        });
        let Some((place, block)) = own else {
            return 1.0;
        };
        let into = place.turn.back(sheet.out).map(|v| -f64::from(v));
        let pieces = block.pieces();
        // Asked at its middle and near its corners: the farthest of those.
        let shares = [
            [0.5, 0.5],
            [0.05, 0.05],
            [0.95, 0.05],
            [0.05, 0.95],
            [0.95, 0.95],
        ];
        let far = shares.map(|share| {
            let on = [0, 1].map(|n| a[n] + (b[n] - a[n]) * share[n]);
            let from = place.into_own(sheet.point(on, -0.001)).map(f64::from);
            leaves(&block, &pieces, from, into).unwrap_or(0.0)
        });
        far.into_iter().fold(0.0, f64::max) as f32 * place.size + 0.01
    }

    /// Adds what's drawn, or cuts it away; one undo step.
    fn make_block3(&mut self, sheet: &Sheet, floor: [[f32; 2]; 2], high: f32) {
        if self.block_tool.cuts {
            self.cut_block3(sheet, floor, high);
            return;
        }
        if high.abs() < SIZES[0] {
            self.message = Some("Move the mouse up or down for how high it is, then click".into());
            return;
        }
        let makes = self.block_tool.makes;
        let (place, size) = stands(sheet, floor, [high.min(0.0), high.max(0.0)], makes);
        let size = size.map(|v| v.clamp(SIZES[0], SIZES[1]));
        let name = super::commands::free_name(&self.world, makes.name());
        let id = self.stand_shape3(&name, self.block_tool.shape(size), &place);
        let step = format!("Draw {name}");
        self.commit(&step);
        self.message = Some(step);
        self.selection.only(id);
    }

    /// Adds something solid called `name`, a `shape` that stands at `place`.
    pub(super) fn stand_shape3(&mut self, name: &str, shape: Shape3, place: &Place3) -> EntityId {
        let made = In3d {
            shape: Some(shape),
            collider: Some(Collider3::default()),
            ..In3d::at(place.at)
        };
        let id = self.world.spawn(name, game::world::Transform::at([0.0; 2]));
        if let Some(entity) = self.world.get_mut(id) {
            entity.in3d = Some(Box::new(made));
        }
        self.put_under_the_top(id);
        self.world.put3(id, place);
        id
    }

    fn cut_block3(&mut self, sheet: &Sheet, floor: [[f32; 2]; 2], high: f32) {
        const NOT_ON: &str = "Cuts away is drawn on a block: a wall, a floor, a box. A ball, a pill and a model can't be cut";
        let found = sheet.whose.and_then(|id| {
            let shape = self.world.in3d(id)?.shape.as_ref()?;
            Some((id, self.world.place3(id)?, shape.block()?))
        });
        let Some((id, place, block)) = found else {
            self.message = Some(NOT_ON.to_string());
            return;
        };
        // From a hair out of it, or a skin of nothing could be left there.
        let (cutter, size) = stands(sheet, floor, [high, 0.01], self.block_tool.makes);
        let mut other = self.block_tool.block(size);
        for at in &mut other.corners {
            let there = cutter.point(at.map(|v| v as f32));
            *at = place.into_own(there).map(f64::from);
        }
        match block.cut(&other) {
            Ok(made) => {
                if let Err(why) = self.be_block3(id, &made) {
                    self.message = Some(why.words().to_string());
                    return;
                }
                let step = super::selection::step_name(&self.world, "Cut", &[id]);
                self.commit(&step);
                self.message = Some(step);
                self.selection.only(id);
            }
            Err(why) => self.message = Some(why.words().to_string()),
        }
    }

    /// Makes the shape of `id` the block `made`, its corners in metres from its place:
    /// that goes along, and what's under it stays where it was.
    pub(super) fn be_block3(&mut self, id: EntityId, made: &Block) -> Result<(), blocks::Trouble> {
        let Some(place) = self.world.place3(id) else {
            return Ok(());
        };
        let own = self.world.iter().filter(|(_, e)| e.parent() == Some(id));
        let under: Vec<(EntityId, Place3)> = own
            .filter_map(|(child, _)| Some((child, self.world.place3(child)?)))
            .collect();
        let is = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
        let Some(shape) = is.and_then(|is| is.shape.as_mut()) else {
            return Ok(());
        };
        let by = shape.be_block(made)?;
        if by.iter().any(|v| v.abs() > 1.0e-6) {
            let at = place.point(by);
            self.world.put3(id, &Place3 { at, ..place });
            for (child, place) in under {
                self.world.put3(child, &place);
            }
        }
        Ok(())
    }

    /// What's being drawn out: its edges, its sides and its measures.
    pub(super) fn draw_new_block3(&self, ui: &egui::Ui, view: &View3) {
        if self.block_tool.makes == Makes::Walls {
            self.draw_new_walls3(ui, view);
            return;
        }
        let (sheet, floor, high) = match self.block_tool.stage {
            Stage::Ready => return,
            Stage::Floor(sheet, floor) => (sheet, floor, 0.0),
            Stage::High(sheet, floor, high, _) => (sheet, floor, high),
        };
        let painter = ui.painter().with_clip_rect(view.picture);
        let cuts = self.block_tool.cuts;
        let ink = if cuts { colour::ERROR } else { colour::ACCENT };
        let [[ax, ay], [bx, by]] = floor;
        let round = [[ax, ay], [bx, ay], [bx, by], [ax, by]];
        let foot = round.map(|at| sheet.point(at, 0.0));
        let top = round.map(|at| sheet.point(at, high));
        for side in [foot, top] {
            let on = side.map(|at| view.screen_of(at).map(|(at, _)| at));
            if let [Some(a), Some(b), Some(c), Some(d)] = on {
                let fill = ink.gamma_multiply(0.12);
                let shape = egui::Shape::convex_polygon(vec![a, b, c, d], fill, egui::Stroke::NONE);
                painter.add(shape);
            }
        }
        for n in 0..4 {
            let next = (n + 1) % 4;
            line3(&painter, view, [foot[n], foot[next]], ink);
            line3(&painter, view, [top[n], top[next]], ink);
            line3(&painter, view, [foot[n], top[n]], ink);
        }
        let middle = |a: V3, b: V3| along(a, along(b, a, -1.0), 0.5);
        let mut said = vec![
            (middle(foot[0], foot[1]), (bx - ax).abs()),
            (middle(foot[1], foot[2]), (by - ay).abs()),
        ];
        if high != 0.0 {
            said.push((middle(foot[2], top[2]), high.abs()));
        }
        for (at, long) in said {
            if let Some((at, _)) = view.screen_of(at) {
                words_at(
                    ui,
                    &painter,
                    at + vec2(8.0, 0.0),
                    &format!("{} m", plain(long)),
                    true,
                );
            }
        }
    }

    /// The Block tool's choices, over the tools at `foot`: the room they take.
    pub(super) fn block_strip3(&mut self, ui: &mut egui::Ui, area: Rect, foot: f32) -> Rect {
        let tool = &mut self.block_tool;
        let buttons = Makes::ALL.map(|(makes, icon, name, what)| NamedButton {
            icon: Some(icon),
            name,
            key: None,
            what,
            on: tool.makes == makes,
        });
        let after = widgets::segmented_width(ui, &CUTS);
        let id = "block strip";
        let (room, end, clicked) = tool_bar::named_bar(ui, area, foot, id, &[&buttons], after);
        let row = egui::Layout::left_to_right(egui::Align::Center);
        let mut at = ui.new_child(egui::UiBuilder::new().max_rect(end).layout(row));
        let before = (tool.makes, tool.cuts);
        if let Some(n) = clicked {
            tool.makes = Makes::ALL[n].0;
        }
        // Walls are only ever added.
        let is_walls = tool.makes == Makes::Walls;
        tool.cuts &= !is_walls;
        widgets::segmented_some(&mut at, "It", &mut tool.cuts, &CUTS, |cuts| {
            !is_walls || !cuts
        });
        if before != (tool.makes, tool.cuts) {
            tool.stage = Stage::Ready;
            tool.new_walls.stop();
        }
        room
    }

    /// What the mouse does with the Block tool now.
    pub(super) fn block_hints3(&self) -> &'static [(&'static str, &'static str)] {
        if self.block_tool.makes == Makes::Walls {
            return self.block_tool.new_walls.hints();
        }
        match (self.block_tool.stage, self.block_tool.cuts) {
            (Stage::Ready | Stage::Floor(..), false) => &[
                ("Drag", "its floor"),
                ("Ctrl", "off the grid"),
                ("Esc", "stop"),
            ],
            (Stage::Ready | Stage::Floor(..), true) => &[
                ("Drag", "on a wall or a floor"),
                ("Ctrl", "off the grid"),
                ("Esc", "stop"),
            ],
            (Stage::High(..), false) => &[
                ("Up, down", "how high"),
                ("Click", "there"),
                ("Esc", "not this one"),
            ],
            (Stage::High(..), true) => &[
                ("Click", "right through"),
                ("Up, down", "less deep"),
                ("Esc", "not this one"),
            ],
        }
    }

    /// How what's drawn next is, while the tool's in hand.
    pub(super) fn new_block_card(&mut self, ui: &mut egui::Ui) {
        if self.block_tool.makes == Makes::Walls {
            self.new_walls_card(ui);
            return;
        }
        let materials = self.material_file_choices();
        let tool = &mut self.block_tool;
        fields::card(ui, "New blocks", |ui| {
            super::materials::file_row(ui, "Material", &mut tool.material, &materials);
            let mut number = |label: &str, value: &mut f32, least: f64| {
                fields::row(ui, label, |ui| {
                    let number = Number {
                        range: least..=10.0,
                        speed: 0.01,
                        ..Number::default()
                    }
                    .unit(" m");
                    fields::number_box(ui, label, value, &number, f32::INFINITY);
                });
            };
            match tool.makes {
                Makes::Room => number("Walls", &mut tool.walls, 0.01),
                Makes::Stairs => number("Each step", &mut tool.steps, 0.02),
                _ => {}
            }
            fields::tip_line(
                ui,
                match tool.makes {
                    Makes::Room => "Its floor and walls are this thick, and it's open on top.",
                    Makes::Stairs => {
                        "They go up the way you drag. Steps are about this high, so they come out even."
                    }
                    Makes::Ramp => "It goes up the way you drag.",
                    _ => {
                        "Drawn on a wall it grows out of it. Cuts away makes a door, a window or a hole of what it's drawn on."
                    }
                },
            );
        });
    }
}

const CUTS: [(bool, &str); 2] = [(false, "Adds"), (true, "Cuts away")];

#[cfg(test)]
#[path = "block_tool3d_tests.rs"]
mod tests;
