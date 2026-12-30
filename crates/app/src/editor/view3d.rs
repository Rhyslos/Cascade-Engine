//! The view of a level in 3D: drawn from where it's looked from, flown
//! through with the right button held, gone round, moved and neared; a click
//! picks. Its compass, its pills and what's marked over the level.

use super::Editor;
use super::bits3d::Of;
use super::commands::Command;
use super::held_mouse::{hold_arrow, keep_arrow};
use super::joint_handles3d::Joint3;
use super::model_files::OnCard;
use super::selection::Selection;
use super::shapes3d::{How, ShapesOnCard, mesh_of};
use super::view_pills::pill_at;
use super::water3d::Waters;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::{tool_bar, widgets};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, pos2, vec2};
use eframe::{egui_wgpu, wgpu};
use game::areas::What;
use game::in3d::{In3d, Is3, Place3, Turn3, V3, along, dot, length};
use game::kinds::Kind;
use game::shown3::Goes;
use game::world::{EntityId, World};
use render::eye::{Eye, Width};
use render::solid::{Behind, Day, Grid, MeshId, Scene, Shows, Solid, Solids, Stands};

/// How much the view sees from top to bottom, in degrees.
const ANGLE: f32 = 50.0;
/// How far the view turns for each point the mouse moves, in degrees.
const TURNS: f32 = 0.2;
/// The nearest to straight up or down it looks.
const STEEPEST: f32 = 89.0;
/// The speeds it flies at: the first a unit a second, each twice the last.
const SPEEDS: std::ops::RangeInclusive<u8> = 1..=8;
/// How many times faster Shift flies.
const FASTER: f32 = 3.0;
/// How long going to somewhere takes, in seconds.
const GLIDES: f32 = 0.26;
/// How far off the middle of the view is when nothing's there, in units.
const NOTHING_THERE: f32 = 12.0;
/// A marker's half size, and the compass's, its ends' and how far in it is.
const MARK: f32 = 10.0;
const COMPASS: f32 = 26.0;
const COMPASS_END: f32 = 8.0;
/// How far a picked camera's edges and a picked sun's line are drawn, in units.
const SHOWN_AHEAD: f32 = 2.0;
/// How quiet what's over the view gets while flying.
const QUIET: f32 = 0.4;

/// Where a level's looked at from, and how it's being moved.
#[derive(Debug, Clone)]
pub(super) struct Look3 {
    pub(super) at: V3,
    /// How far it's turned right from forward, and up from level, in degrees.
    pub(super) right: f32,
    pub(super) up: f32,
    pub(super) speed: u8,
    /// The right button's held: the mouse looks and the keys fly.
    pub(super) flying: bool,
    /// How the level's drawn.
    shown: Shown3,
    /// Where the mouse was when flying began, and goes back to.
    flew_from: Option<Pos2>,
    glide: Option<Glide>,
    /// What a drag goes round, or how far off what it moves along is.
    round: Option<V3>,
    far: f32,
    /// The corner a box that picks is drawn from, and whether it adds.
    boxing: Option<(Pos2, bool)>,
    /// How far across the line is that compares the level's look with none.
    pub(super) compares: Option<f32>,
}

/// How a level's drawn to work on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown3 {
    /// In its own colours, in an even white light on a dark ground.
    Shaded,
    /// As the game shows it: its sun, its sky and its fog.
    Lit,
    /// All in one grey.
    Plain,
}

impl Shown3 {
    const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::Shaded, "Shaded", "even light"),
        (Self::Lit, "Lit", "as the game"),
        (Self::Plain, "Plain", "all grey"),
    ];
}

/// The light a level's worked on in: white, from over the left shoulder.
const WORK_LIGHT: Day = Day {
    to_sun: [-0.42, 0.78, -0.46],
    sun: [1.0; 3],
    sun_bright: 0.62,
    top: [0.62, 0.63, 0.65],
    foot: [0.62, 0.63, 0.65],
    ground: [0.42; 3],
    fog: None,
    corners: render::solid::CORNERS,
};

/// `colour` as shares of 1.
pub(super) fn shares(colour: Color32) -> [f32; 3] {
    let [r, g, b, _] = colour.to_array();
    [r, g, b].map(|v| f32::from(v) / 255.0)
}

/// On its way somewhere.
#[derive(Debug, Clone, Copy)]
struct Glide {
    from: (V3, [f32; 2]),
    to: (V3, [f32; 2]),
    share: f32,
}

impl Default for Look3 {
    /// Up behind the middle, on the left, looking down at it.
    fn default() -> Self {
        Self {
            at: [-6.0, 6.0, -13.0],
            right: 25.0,
            up: -22.0,
            speed: 4,
            flying: false,
            shown: Shown3::Shaded,
            flew_from: None,
            glide: None,
            round: None,
            far: NOTHING_THERE,
            boxing: None,
            compares: None,
        }
    }
}

impl Look3 {
    /// What it sees with.
    pub(super) fn eye(&self) -> Eye {
        Eye::looking(self.at, self.right, self.up, Width::Angle(ANGLE))
    }

    /// Sets off to look from `place`, the way it's turned.
    pub(super) fn look_as(&mut self, place: &Place3) {
        let [up, right, _] = place.turn.degrees();
        self.go(place.at, right, (-up).clamp(-STEEPEST, STEEPEST));
    }

    /// Turned by a mouse moved `by` points.
    fn turn(&mut self, by: egui::Vec2) {
        self.right = (self.right + by.x * TURNS).rem_euclid(360.0);
        self.up = (self.up - by.y * TURNS).clamp(-STEEPEST, STEEPEST);
    }

    /// Turned the same, staying as far from `round` and with it in the same
    /// place in the picture.
    fn go_round(&mut self, round: V3, by: egui::Vec2) {
        let was = self.eye().ways;
        let off = along(round, self.at, -1.0);
        let own = was.map(|way| dot(way, off));
        self.turn(by);
        let now = self.eye().ways;
        self.at = (0..3).fold(round, |at, n| along(at, now[n], -own[n]));
    }

    /// Sets off to look from `at`, turned `right` and `up`.
    fn go(&mut self, at: V3, right: f32, up: f32) {
        let turn = (right - self.right + 180.0).rem_euclid(360.0) - 180.0;
        self.glide = Some(Glide {
            from: (self.at, [self.right, self.up]),
            to: (at, [self.right + turn, up]),
            share: 0.0,
        });
    }

    /// Goes on with where it's gliding, `seconds` later; whether it's still on
    /// its way.
    pub(super) fn glide(&mut self, seconds: f32) -> bool {
        let Some(glide) = &mut self.glide else {
            return false;
        };
        glide.share = (glide.share + seconds / GLIDES).min(1.0);
        let eased = 1.0 - (1.0 - glide.share).powi(3);
        let mix = |a: f32, b: f32| a + (b - a) * eased;
        let (from, to) = (glide.from, glide.to);
        self.at = [0, 1, 2].map(|n| mix(from.0[n], to.0[n]));
        self.right = mix(from.1[0], to.1[0]);
        self.up = mix(from.1[1], to.1[1]);
        if glide.share >= 1.0 {
            self.glide = None;
        }
        self.glide.is_some()
    }

    /// Flies for `seconds` with `keys` held: right, up and forward, each from
    /// -1 to 1.
    fn fly(&mut self, keys: V3, faster: bool, seconds: f32) {
        let [right, _, forward] = self.eye().ways;
        let way = along(right.map(|n| n * keys[0]), forward, keys[2]);
        let way = along(way, [0.0, 1.0, 0.0], keys[1]);
        let long = length(way);
        if long < 1.0e-6 {
            return;
        }
        let speed = 2.0f32.powi(i32::from(self.speed) - 1) * if faster { FASTER } else { 1.0 };
        self.at = along(self.at, way, speed * seconds / long);
    }
}

/// Where the picture of a 3D level is in the window, and what it's seen with.
#[derive(Debug, Clone, Copy)]
pub(super) struct View3 {
    pub(super) picture: Rect,
    pub(super) eye: Eye,
    size: [u32; 2],
    per_point: f32,
}

impl View3 {
    /// One filling `area`, on a screen with `per_point` pixels a point.
    pub(super) fn over(area: Rect, eye: Eye, per_point: f32) -> Self {
        let side = |points: f32| (points * per_point).round().max(1.0) as u32;
        Self {
            picture: area,
            eye,
            size: [side(area.width()), side(area.height())],
            per_point,
        }
    }

    /// The window point over a place in the world, and how far ahead it is:
    /// none for one behind.
    pub(super) fn screen_of(&self, at: V3) -> Option<(Pos2, f32)> {
        let ([x, y], ahead) = self.eye.to_pixel(at, self.size)?;
        Some((self.picture.min + vec2(x, y) / self.per_point, ahead))
    }

    /// The line into the world under a window point.
    pub(super) fn line(&self, at: Pos2) -> (V3, V3) {
        let by = (at - self.picture.min) * self.per_point;
        self.eye.line([by.x, by.y], self.size)
    }

    /// How many units a point of the window is, `ahead` of the eye.
    pub(super) fn units_a_point(&self, ahead: f32) -> f32 {
        self.eye.units_a_pixel(ahead, self.size) * self.per_point
    }
}

/// What a 3D level is drawn with, and what was drawn last.
#[derive(Debug)]
pub(super) struct Drawn3 {
    solids: Solids,
    shapes: ShapesOnCard,
    /// A box of calm water, how water looks, and the surfaces with waves.
    water: Option<MeshId>,
    waters: Waters,
    grounds: super::ground_card3d::GroundsOnCard,
    blocks: super::blocks3d::BlocksOnCard,
    lines: super::lines3d::LinesOnCard,
    pub(super) models: OnCard,
    bits: super::bits3d::BitsOnCard,
    last: Option<(Scene, Vec<Solid>, Vec<render::solid::Rows>)>,
    /// How the last was finished; when it was drawn, and when what's in it last
    /// changed, for a brightness that settles.
    finished: Option<(render::finish::Finish, f32)>,
    drawn_at: f64,
    changed_at: f64,
    /// A material changed this frame: what wears it is drawn again.
    pub(super) changed: bool,
    /// How many times one did.
    looks_changed: u64,
}

/// How far off what's solid is outlined, in units, and how much of it.
const SOLIDS_SEEN: f32 = 60.0;
const MOST_SOLIDS: usize = 400;
/// How long after the last change a brightness goes on settling, in seconds.
const SETTLES: f64 = 6.0;
/// How far within its room water is drawn, in units.
pub(super) const WITHIN: f32 = 0.01;

impl Drawn3 {
    pub(super) fn new(gpu: &egui_wgpu::RenderState) -> Self {
        let without = crate::graphics::is_without_a_card(&gpu.adapter);
        let mut solids = Solids::new(&gpu.device, &gpu.queue, without);
        let shapes = ShapesOnCard::new(gpu, &mut solids);
        let water = solids.add_mesh(&gpu.device, &gpu.queue, &mesh_of(Is3::Box));
        Self {
            solids,
            shapes,
            water,
            waters: Waters::default(),
            grounds: Default::default(),
            blocks: Default::default(),
            lines: Default::default(),
            models: OnCard::default(),
            bits: super::bits3d::BitsOnCard::default(),
            last: None,
            finished: None,
            drawn_at: 0.0,
            changed_at: 0.0,
            changed: false,
            looks_changed: 0,
        }
    }

    /// One of the shapes there are, a unit each way.
    pub(super) fn shape_of(&self, is: Is3) -> Option<MeshId> {
        self.shapes.known(is)
    }

    /// Draws `things` into a picture of their own.
    pub(super) fn draw_apart(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        target: &render::Target,
        scene: &Scene,
        things: &[Solid],
        hooks: &[render::solid::Rows],
    ) {
        // The stage has lights of its own, and no look.
        self.solids.finish(None);
        self.solids.light(Vec::new());
        self.solids
            .draw(&gpu.device, &gpu.queue, target, scene, things, hooks);
    }

    /// The models on the card.
    pub(super) fn models_on_card(&self) -> &OnCard {
        &self.models
    }

    /// Puts what `shown` has, a level and a page's model, on the card from what
    /// was read since; whether any was.
    pub(super) fn put_models_of(
        &mut self,
        models: &mut super::model_files::ModelFiles,
        shown: (&World, Option<crate::library::AssetId>),
        gpu: &egui_wgpu::RenderState,
    ) -> bool {
        let any = Editor::put_models(models, shown, gpu, &mut self.solids, &mut self.models);
        if any {
            self.last = None;
        }
        any
    }

    /// Notes that a material on the card changed.
    pub(super) fn material_changed(&mut self) {
        self.changed = true;
        self.looks_changed += 1;
        self.last = None;
    }

    /// The card's own part, to put things on it.
    pub(super) fn solids(&mut self) -> &mut Solids {
        &mut self.solids
    }

    /// Lets go of the models `world` doesn't show.
    pub(super) fn keep_models_of(&mut self, world: &World, also: Option<crate::library::AssetId>) {
        self.models.keep_only(&mut self.solids, world, also);
        self.last = None;
    }
}

/// How far the mouse moved this frame, though it's held in place.
pub(super) fn moved_by(pointer: &egui::PointerState) -> egui::Vec2 {
    let hand = pointer.motion().unwrap_or(egui::Vec2::ZERO);
    let arrow = pointer.delta();
    // Elsewhere the arrow isn't held, and a pen or a remote screen tells its
    // place as if it were how far it moved.
    if cfg!(windows) || (arrow == egui::Vec2::ZERO && hand.length() < 200.0) {
        hand
    } else {
        arrow
    }
}

/// The light a level's in: its sun's, or without one the sky's alone.
pub(super) fn day_of(world: &World) -> Day {
    let sun = world
        .having(Kind::Sun3)
        .into_iter()
        .filter(|id| !world.hidden(*id))
        .find_map(|id| Some((world.in3d(id)?.sun.clone()?, world.place3(id)?)));
    let usual = Day::default();
    let Some((sun, place)) = sun else {
        return Day {
            sun_bright: 0.0,
            fog: None,
            ..usual
        };
    };
    Day {
        to_sun: place.turn.0[2].map(|n| -n),
        sun: sun.colour,
        sun_bright: usual.sun_bright * sun.bright,
        top: sun.sky,
        foot: sun.foot,
        ground: usual.ground,
        fog: sun.fog.map(|from| [from, from * 5.0 + 1.0]),
        corners: sun.corners,
    }
}

/// Whether `id`, or something it's under, is among `picked`.
pub(super) fn is_picked(world: &World, picked: &Selection, id: EntityId) -> bool {
    let mut at = Some(id);
    while let Some(now) = at {
        if picked.has(now) {
            return true;
        }
        at = world.get(now).and_then(|e| e.parent());
    }
    false
}

/// How far `way` is met from `from` along what a level has, or `NOTHING_THERE`.
fn far_along(world: &World, (from, way): (V3, V3)) -> f32 {
    world
        .met3(from, way, None)
        .map_or(NOTHING_THERE, |met| met.far)
}

/// Whether something with a light is nothing else besides.
fn is_bare(is: Option<&In3d>) -> bool {
    is.is_some_and(|is| {
        let looks =
            is.shape.is_some() || is.model.is_some() || is.ground.is_some() || is.line.is_some();
        !looks && is.camera.is_none() && is.character.is_none() && is.area.is_none()
    })
}

/// The lamps of `world` at `time`, as they're drawn, each where `place_of` has it.
pub(super) fn lamps_of(
    world: &World,
    place_of: &impl Fn(EntityId) -> Option<Place3>,
    time: f64,
) -> Vec<render::Lamp> {
    let lit = world.lit3(time).into_iter();
    lit.filter_map(|lit| {
        let place = place_of(lit.id)?;
        let light = lit.light;
        Some(render::Lamp {
            name: lit.id.to_bits(),
            at: place.at,
            colour: light.colour,
            bright: light.bright * LAMP_BRIGHT,
            reach: light.reach,
            cone: light.cone.map(|wide| (place.turn.0[2], wide, light.soft)),
            shades: !light.no_shadow,
        })
    })
    .collect()
}

/// How bright a light as made is a metre away, where the sun's about 2.
const LAMP_BRIGHT: f32 = 5.0;

/// The icon and name of what `entity` is in 3D.
pub(super) fn kind_of(entity: &game::world::Entity) -> (Icon, &'static str) {
    let is = entity.in3d.as_deref();
    if is.is_some_and(|is| is.sun.is_some()) {
        (Icon::Sun, "Sun and sky")
    } else if let Some(light) = is.and_then(|is| is.light).filter(|_| is_bare(is)) {
        (
            Icon::Bulb,
            if light.cone.is_some() {
                "Spotlight"
            } else {
                "Lamp"
            },
        )
    } else if is.is_some_and(|is| is.camera.is_some()) {
        (Icon::Camera, "Camera")
    } else if is.is_some_and(|is| is.character.is_some()) {
        (Icon::Person, "Character")
    } else if let Some(shape) = is.and_then(|is| is.shape.as_ref()) {
        (Icon::Cube, shape.is.name())
    } else if is.is_some_and(|is| is.ground.is_some()) {
        (Icon::Cube, "Ground")
    } else if is.is_some_and(|is| is.line.is_some()) {
        (Icon::Bend, "Line")
    } else if is.is_some_and(|is| is.model.is_some()) {
        (Icon::Cube, "Model")
    } else if let Some(area) = is.and_then(|is| is.area.as_ref()) {
        (Icon::Zone, area.does.name())
    } else {
        (Icon::Empty, "Entity")
    }
}

/// How much a moment stretches the look of `id`: across, up and forward.
pub(super) fn stretched(world: &World, id: EntityId) -> V3 {
    let felt = world.felt(id).map_or([1.0; 2], |felt| felt.stretch);
    [felt[0], felt[1], felt[0]]
}

/// `colour` with the flash of a moment on `id` over it.
pub(super) fn flashed(world: &World, id: EntityId, colour: [f32; 3]) -> [f32; 3] {
    match world.felt(id).and_then(|felt| felt.flash) {
        Some([r, g, b, a]) => [0, 1, 2].map(|n| colour[n] + ([r, g, b][n] - colour[n]) * a),
        None => colour,
    }
}

impl Editor {
    /// Whether the project's game is in 3D.
    pub(super) fn in_3d(&self) -> bool {
        self.project.as_ref().is_some_and(|p| p.file.in_3d)
    }

    /// The level in 3D, to work on.
    pub(super) fn viewport3(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
        let area = ui.max_rect();
        ui.set_clip_rect(area.intersect(ui.clip_rect()));
        self.claim_keys(ui, area, super::commands::KeysOn::Level);
        let per_point = ui.ctx().pixels_per_point();
        let seconds = ui.input(|i| i.stable_dt).min(0.05);
        if self.look3.glide(seconds) {
            ui.ctx().request_repaint();
        }
        let before = View3::over(area, self.look3.eye(), per_point);
        self.steer3(ui, area, &before);
        // Seen from where steering put it, not a frame late.
        let view = View3::over(area, self.look3.eye(), per_point);
        self.draw3(ui, gpu, &view, true);
        self.solid_marks3(ui, &view);
        self.marks3(ui, &view);
        self.compare_line3(ui, area);
        self.draw_new_block3(ui, &view);
        self.over_view3(ui, area, &view);
    }

    /// The game in 3D, through its camera.
    pub(super) fn game_view3(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
        let area = ui.max_rect();
        ui.interact(
            area,
            ui.id().with("game view"),
            egui::Sense::click_and_drag(),
        );
        self.held_mouse.picture = Some(area);
        let camera = self.world.camera3().and_then(|id| {
            let angle = self.world.sees3(id)?;
            Some((self.between.place3(&self.world, id)?, angle))
        });
        let Some((place, angle)) = camera else {
            ui.painter().rect_filled(area, 0.0, Color32::BLACK);
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                "The level has no camera to look through: Create › Camera adds one",
                text::row(),
                colour::TEXT_BODY,
            );
            return;
        };
        let shaken = self.world.shaken3(self.clock.ticks());
        let shaken = Turn3::from_degrees(shaken);
        let eye = Eye {
            at: place.at,
            ways: place.turn.then(&shaken).0,
            width: Width::Angle(angle),
        };
        let view = View3::over(area, eye, ui.ctx().pixels_per_point());
        self.draw3(ui, gpu, &view, false);
        let game = self.game.as_ref();
        let [flash, fade] = game.map_or([None; 2], |g| [g.flashing(), g.faded()]);
        super::viewport::lay_over(ui, area, flash);
        // As big as they'd be over a flat picture that fills the view.
        let per_point = ui.ctx().pixels_per_point();
        let room = [area.width() * per_point, area.height() * per_point];
        let fit = render::PixelSettings {
            scaling: render::Scaling::Smooth,
            ..self.pixels
        }
        .fit_shape(room, render::Shapes::ShowMore);
        self.hud_in(ui, area, fit.resolution);
        super::viewport::lay_over(ui, area, fade);
        if !self.held_mouse.is_held() {
            self.show_pointer(ui, area, fit.scale[0] / per_point);
        }
        if !self.is_alone() {
            self.solid_marks3(ui, &view);
            self.game_pill(ui, area);
            self.frame_rate(ui, area);
            self.looking_back_bar(ui, area, area.bottom() - size::TOOL_BAR_GAP);
        }
    }

    /// Draws the level through `view`; to `edit`, with what's picked outlined
    /// and the grid under it.
    fn draw3(&mut self, ui: &egui::Ui, gpu: &egui_wgpu::RenderState, view: &View3, edit: bool) {
        let made_again = self
            .shown
            .as_ref()
            .is_none_or(|shown| shown.target.size() != view.size);
        self.prepare(gpu, view.size, wgpu::FilterMode::Linear);
        self.keep_models(ui.ctx());
        self.keep_looks();
        let finishing = self.finishing3(edit, 0.0);
        let brushed = self.brushed3();
        let edited_line = self.edited_line3().filter(|_| edit);
        let drawn = self.drawn3.get_or_insert_with(|| Drawn3::new(gpu));
        let shown = (&self.world, self.model_page.seen());
        drawn.put_models_of(&mut self.models, shown, gpu);
        let on_card = (&mut drawn.solids, &drawn.models, &self.material_looks);
        if drawn.bits.follow(gpu, on_card, &self.world) {
            drawn.last = None;
        }
        if drawn.grounds.follow(gpu, &mut drawn.solids, &self.world) {
            drawn.last = None;
        }
        if drawn.blocks.follow(gpu, &mut drawn.solids, &self.world) {
            drawn.last = None;
        }
        if drawn
            .lines
            .follow(gpu, (&mut drawn.solids, &drawn.models), &self.world)
        {
            drawn.last = None;
        }
        let Some(target) = &self.shown else {
            return;
        };
        let world = &self.world;
        let none = Selection::default();
        let picked = if edit { &self.selection } else { &none };
        let plain = edit && self.look3.shown == Shown3::Plain;
        let place_of = |id: EntityId| {
            if edit {
                world.place3(id)
            } else {
                self.between.place3(world, id)
            }
        };
        if !edit && world.has_looks() {
            // Before code goes to its first, which would be waited for.
            drawn.solids.ready_to_finish(&gpu.device);
        }
        let late = if edit {
            0.0
        } else {
            self.between
                .late(1.0 / self.clock.ticks_per_second() as f32)
        };
        let looks = &self.material_looks;
        let mut solids: Vec<Solid> = Vec::new();
        let how = How {
            looks,
            looks_changed: drawn.looks_changed,
            plain,
            picked,
            between: (!edit).then_some(&self.between),
        };
        let between = (!edit).then_some(&self.between);
        drawn
            .blocks
            .draw(world, (looks, picked), (plain, between), &mut solids);
        let on_card = (gpu, &mut drawn.solids);
        if drawn.shapes.follow(on_card, world, &how, &mut solids) {
            drawn.last = None;
        }
        let models = &drawn.models;
        let grid = (edit && self.snapping.show_grid).then(|| Grid {
            height: 0.0,
            cell: self.snapping.in_3d.cell,
            axes: [shares(colour::AXIS_X), shares(colour::AXIS_Z)],
        });
        let in_game_light = !edit || self.look3.shown == Shown3::Lit;
        let scene = Scene {
            eye: view.eye,
            day: match (in_game_light, self.entity_file) {
                (false, _) => WORK_LIGHT,
                (true, true) => Day::default(),
                (true, false) => day_of(world),
            },
            behind: (!in_game_light).then(|| Behind {
                top: shares(colour::VIEW_TOP),
                foot: shares(colour::VIEW_FOOT),
                under: shares(colour::VIEW_UNDER),
            }),
            grid,
            outline: (shares(colour::ACCENT), 1.5 * view.per_point),
            plain,
            dry: super::water3d::dry_rooms(world, place_of, view.eye.at),
            time: if drawn.waters.is_any() {
                // Kept short, or its ripples would stutter after some hours.
                (world.waved_for() % 3600.0) as f32 - late
            } else {
                0.0
            },
            under: world
                .under_water3(view.eye.at)
                .filter(|_| !plain)
                .map(|area| (area.colour, area.clear)),
        };
        let lamps = if in_game_light {
            // A flame's still while the level's worked on.
            let time = if edit { 0.0 } else { self.clock.time() };
            lamps_of(world, &place_of, time)
        } else {
            Vec::new()
        };
        let shows = Shows::over(&scene, view.size, &lamps);
        if drawn.waters.follow(
            gpu,
            &mut drawn.solids,
            world,
            place_of,
            (view.eye.at, late, &shows),
        ) {
            drawn.last = None;
        }
        let waters = &drawn.waters;
        // Where each model's hooks are, all of them once for as many as stand
        // with nothing done to them.
        let mut hooks: Vec<render::solid::Rows> = Vec::new();
        let mut rest: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
        for id in world.having(Kind::Model3) {
            let Some(model) = world.in3d(id).and_then(|is| is.model.as_ref()) else {
                continue;
            };
            let own = models.rest(&model.file);
            if !own.is_empty() && !rest.contains_key(model.file.as_str()) {
                rest.insert(&model.file, hooks.len() as u32);
                hooks.extend(own);
            }
        }
        for id in world.having(Kind::Line3) {
            let line = world.in3d(id).and_then(|is| is.line.as_deref());
            for own in line.iter().flat_map(|line| &line.along) {
                let hung = models.rest(&own.file);
                if !hung.is_empty() && !rest.contains_key(own.file.as_str()) {
                    rest.insert(&own.file, hooks.len() as u32);
                    hooks.extend(hung);
                }
            }
        }
        let of_lines = (looks, picked, edited_line);
        let of_models = (models, &rest);
        drawn
            .lines
            .draw(world, of_lines, of_models, (plain, between), &mut solids);
        for id in world.having(Kind::Model3) {
            let is = world.in3d(id).filter(|is| is.broken.is_none());
            let model = is.and_then(|is| is.model.as_ref());
            let Some(model) = model.filter(|_| !world.hidden(id)) else {
                continue;
            };
            let (Some(place), known) = (place_of(id), world.known3(id)) else {
                continue;
            };
            let felt = stretched(world, id);
            let ways = [0, 1, 2].map(|n| place.turn.0[n].map(|v| v * place.size * felt[n]));
            // How it stands is only worked out if any of it may be seen.
            let bends = known.filter(|k| k.moves.is_some() && !world.strays3(id));
            let is_seen = bends.is_none_or(|known| {
                let widest = place.size.abs() * felt[0].abs().max(felt[1].abs());
                let far = known.farthest(models.held(&model.file)) * widest;
                shows.may_show(place.at, far)
            });
            if !is_seen {
                continue;
            }
            // Its own hooks if it's playing something.
            let bones = world.moves3(id).zip(world.bones_of3(id, late));
            let hangs = match bones {
                Some((moves, bones)) => {
                    hooks.extend(moves.skeleton.hung(&bones));
                    Some((hooks.len() - moves.skeleton.hooks.len()) as u32)
                }
                None => rest.get(model.file.as_str()).copied(),
            };
            let is_picked = is_picked(world, picked, id);
            let wears = |own: &str| looks.skin(model.wears(&known?.is, own)?);
            let tint = flashed(world, id, if plain { [0.5; 3] } else { [1.0; 3] });
            let parts = models.parts(&model.file).iter();
            solids.extend(parts.map(|(part, own)| Solid {
                mesh: *part,
                wears: wears(own),
                stands: Stands { ways, at: place.at },
                tint,
                hooks: hangs,
                shades: !model.no_shadow,
                picked: is_picked,
                stays_out: false,
            }));
        }
        let grounds = world.having(Kind::Ground3);
        let grounds = grounds
            .into_iter()
            .filter(|id| !world.hidden(*id))
            .filter_map(|id| {
                let place = place_of(id)?;
                let ways = place.turn.0.map(|way| way.map(|v| v * place.size));
                // Outlined all over it would only be in the way of the brush.
                let is_picked = is_picked(world, picked, id) && brushed != Some(id);
                let tint = if plain { [0.5; 3] } else { [1.0; 3] };
                Some(drawn.grounds.pieces(id).map(move |mesh| Solid {
                    mesh,
                    wears: None,
                    stands: Stands { ways, at: place.at },
                    tint,
                    hooks: None,
                    shades: true,
                    picked: is_picked,
                    stays_out: false,
                }))
            })
            .flatten();
        let of_bits = world.having(Kind::Broken3).into_iter();
        let bits = of_bits
            .filter(|id| !world.hidden(*id))
            .filter_map(|id| {
                let is = world.in3d(id)?;
                let (bit, place) = is.broken.as_deref().zip(place_of(id))?;
                let [low, high] = bit.bounds()?;
                // About to go for good, it shrinks to its middle.
                let share = world.lies3(id);
                let middle = [0, 1, 2].map(|n| 0.5 * (low[n] + high[n]) * (1.0 - share));
                let ways = place.turn.0.map(|way| way.map(|v| v * place.size * share));
                let no_shadow = match (&is.model, &is.shape) {
                    (Some(model), _) => model.no_shadow,
                    (None, shape) => shape.as_ref().is_some_and(|s| s.no_shadow),
                };
                let is_picked = is_picked(world, picked, id);
                let known = world.known3(id);
                let wears = move |of: &Of| match (of, &is.model, &is.shape) {
                    (Of::Shape, _, Some(shape)) => looks.skin(&shape.material),
                    (Of::Own(own), Some(model), _) => looks.skin(model.wears(&known?.is, own)?),
                    // Its own colour inside is just that.
                    (Of::Inside, _, _) if bit.inside.is_some() => None,
                    (Of::Inside, Some(_), _) => looks.skin(looks.inside_like(world.worn3(id)?)?),
                    (Of::Inside, None, Some(shape)) => {
                        looks.skin(looks.inside_like(&shape.material)?)
                    }
                    _ => None,
                };
                Some(drawn.bits.parts(id).iter().map(move |(part, of)| Solid {
                    mesh: *part,
                    wears: wears(of),
                    stands: Stands {
                        ways,
                        at: place.point(middle),
                    },
                    tint: flashed(world, id, if plain { [0.5; 3] } else { [1.0; 3] }),
                    hooks: None,
                    shades: !no_shadow,
                    picked: is_picked,
                    stays_out: false,
                }))
            })
            .flatten();
        let water = drawn.water;
        let pools = world.having(Kind::Area3);
        let pools = pools.into_iter().filter_map(|id| {
            let area = world.in3d(id)?.area.as_deref()?;
            if area.does != What::Water || area.off || world.hidden(id) {
                return None;
            }
            let place = place_of(id)?;
            let tint = if plain { [0.4; 3] } else { area.colour };
            let wears = waters.skin(area);
            if let Some(mesh) = waters.of(id) {
                return Some(Solid {
                    mesh,
                    wears,
                    stands: Stands {
                        ways: [0, 1, 2].map(|n| [0, 1, 2].map(|m| f32::from(u8::from(n == m)))),
                        at: place.at,
                    },
                    tint,
                    hooks: None,
                    shades: false,
                    picked: false,
                    stays_out: area.full.is_none(),
                });
            }
            if area.full.is_some() {
                // An empty tank.
                return None;
            }
            // A hair within its room, or it would flicker with the walls and the
            // floor right at its sides.
            let size = area
                .size
                .map(|s| (s * place.size - 2.0 * WITHIN).max(WITHIN));
            Some(Solid {
                mesh: water?,
                wears,
                stands: Stands {
                    ways: [0, 1, 2].map(|n| place.turn.0[n].map(|v| v * size[n])),
                    at: along(place.at, place.turn.0[1], 2.0 * WITHIN),
                },
                tint,
                hooks: None,
                shades: false,
                picked: false,
                stays_out: true,
            })
        });
        solids.extend(grounds.chain(pools).chain(bits));
        let now = ui.input(|i| i.time);
        let finishing = in_game_light.then_some(finishing).flatten().map(|mut how| {
            if let Some(passed) = &mut how.passed {
                *passed = (now - drawn.drawn_at) as f32;
            }
            how
        });
        let finished = finishing.map(|f| (f.how, f.plain_to));
        let settles = !edit && finishing.is_some_and(|f| f.how.settles);
        let is_settling = settles && now - drawn.changed_at < SETTLES;
        let same = !made_again
            && drawn.finished == finished
            && drawn.solids.is_lit_by(&lamps)
            && drawn
                .last
                .as_ref()
                .is_some_and(|(was, had, bent)| *was == scene && *had == solids && *bent == hooks);
        if !same {
            drawn.changed_at = now;
        }
        if !same || is_settling {
            drawn.drawn_at = now;
            drawn.finished = finished;
            let into = &target.target;
            drawn.solids.finish(finishing);
            drawn.solids.light(lamps);
            drawn
                .solids
                .draw(&gpu.device, &gpu.queue, into, &scene, &solids, &hooks);
            drawn.last = Some((scene, solids, hooks));
        }
        match &target.quick {
            Some(quick) => quick.show(ui.painter(), view.picture, false),
            None => {
                ui.painter().image(
                    target.texture,
                    view.picture,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
    }

    /// What's under the window point `at`: a marker, or the nearest shape.
    pub(super) fn under3(&self, view: &View3, at: Pos2) -> Option<EntityId> {
        if !view.picture.contains(at) {
            return None;
        }
        let mark = self
            .marked3(view)
            .into_iter()
            .filter(|(_, spot, _, _)| spot.distance(at) <= MARK)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((id, ..)) = mark {
            return Some(id);
        }
        if let Some(id) = self.under_bare_line3(view, at) {
            return Some(id);
        }
        let (from, way) = view.line(at);
        self.world.met3(from, way, None).map(|met| met.id)
    }

    /// What's in the level with nothing to see, where its marker goes, how far
    /// ahead that is and its icon.
    fn marked3(&self, view: &View3) -> Vec<(EntityId, Pos2, f32, Icon)> {
        self.world
            .iter()
            .filter(|(id, e)| {
                let has_line =
                    |is: &In3d| is.line.as_ref().is_some_and(|line| !line.along.is_empty());
                let is_seen = |is: &In3d| {
                    is.shape.is_some() || has_line(is) || self.world.shell(*id).is_some()
                };
                e.in3d.as_deref().is_some_and(|is| !is_seen(is))
                    && !self.world.hidden(*id)
                    && self.edited_line3() != Some(*id)
            })
            .filter_map(|(id, e)| {
                let (at, ahead) = view.screen_of(self.world.place3(id)?.at)?;
                let near = view.picture.expand(MARK).contains(at);
                near.then(|| (id, at, ahead, kind_of(e).0))
            })
            .collect()
    }

    /// The mouse and keys over the view: the right button flies, the middle one
    /// moves it, Alt goes round, the wheel nears; a click picks, a drag draws a
    /// box that picks.
    fn steer3(&mut self, ui: &mut egui::Ui, area: Rect, view: &View3) {
        let response = ui.interact(
            area,
            ui.id().with("view in 3d"),
            egui::Sense::click_and_drag(),
        );
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let ctrl = ui.input(|i| i.modifiers.command);
        self.fly3(ui, &response);
        if self.look3.flying {
            self.hovered = None;
            return;
        }
        self.go_round_and_along3(ui, &response, view);
        if response.hovered() {
            self.near3(ui, view, pointer);
        }
        if self.look3.round.is_none() && self.brush_ground3(ui, &response, view) {
            self.hovered = None;
            return;
        }
        if self.look3.round.is_none() && self.draw_blocks3(ui, &response, view) {
            self.hovered = None;
            return;
        }
        if self.look3.round.is_none() && self.join_click3(&response, view) {
            self.hovered = pointer.and_then(|at| self.under3(view, at));
            return;
        }
        if self.look3.round.is_none() && self.draw_line3(ui, &response, view) {
            self.hovered = None;
            return;
        }
        let handled = self.look3.round.is_none()
            && if self.pulls_parts3() {
                self.pull_parts3(ui, &response, view)
            } else {
                self.drag_handles3(ui, &response, view)
            };
        if let Some(at) = response.interact_pointer_pos()
            && response.double_clicked()
            && self.take_corner3(view, at)
        {
            return;
        }
        if handled && !response.secondary_clicked() {
            self.hovered = None;
            return;
        }
        let on = response
            .interact_pointer_pos()
            .and_then(|at| self.under3(view, at));
        if response.clicked_by(egui::PointerButton::Primary) {
            self.selection.click(on, ctrl);
        }
        self.entity_clicks(&response, on);
        self.box3_pick(ui, &response, view, pointer, ctrl);
        self.drop_from_library3(ui, &response, view);
        self.hovered = pointer
            .filter(|_| response.hovered() && !ui.input(|i| i.pointer.any_down()))
            .and_then(|at| self.under3(view, at));
    }

    /// A file let go over the view: a saved entity stands on what's under the
    /// mouse, and code and sounds go on it.
    fn drop_from_library3(&mut self, ui: &egui::Ui, response: &egui::Response, view: &View3) {
        use crate::library::Kind as File;
        let Some(at) = ui
            .input(|i| i.pointer.any_released().then(|| i.pointer.latest_pos()))
            .flatten()
            .filter(|at| response.hovered() && view.picture.contains(*at))
        else {
            return;
        };
        let Some(dragged) =
            egui::DragAndDrop::take_payload::<super::library_panel::Dragged>(ui.ctx())
        else {
            return;
        };
        let (from, way) = view.line(at);
        let mut place = along(from, way, far_along(&self.world, (from, way)));
        // On the grid's steps along the ground, as a handle would put it.
        let step = self.snapping.steps3().step;
        if step > 0.0 {
            for n in [0, 2] {
                place[n] = (place[n] / step).round() * step + 0.0;
            }
        }
        let onto = self.under3(view, at);
        match dragged.kind {
            File::Entity => self.place_copy_at(&dragged, [0.0; 2], Some(place)),
            File::Model => {
                let file = dragged.id.as_ref().map(|id| id.as_str().to_string());
                let is_along = file
                    .is_some_and(|file| self.drop_along_line3(view, at, (&file, &dragged.name)));
                if !is_along {
                    self.place_model(&dragged, place);
                }
            }
            File::Material => {
                let key = dragged.id.as_ref().map(|id| id.as_str().to_string());
                if !key.is_some_and(|key| {
                    self.drop_on_face3(view, at, &key) || self.drop_on_line3(view, at, &key)
                }) {
                    self.drop_material(&dragged, onto);
                }
            }
            File::Code | File::Flow => {
                if let Some(id) = onto {
                    self.drop_code(id, &dragged.path);
                }
            }
            File::MadeSound | File::Sound if onto.is_some() => {
                self.drop_sound(&dragged, onto, [0.0; 2]);
            }
            File::Picture | File::Sprite | File::TileMap => {
                self.message = Some(format!(
                    "{} is for a 2D game: a 3D level has shapes and models",
                    dragged.name
                ));
            }
            _ => {}
        }
    }

    /// The right button held: the mouse looks, the keys fly, the wheel sets how
    /// fast.
    fn fly3(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let held = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.secondary_down());
        let begins = held && !self.look3.flying;
        if held != self.look3.flying {
            self.look3.flying = held;
            self.look3.glide = None;
            if held {
                self.look3.flew_from = ui.input(|i| i.pointer.press_origin());
            }
            // Held where it is, so it never meets the screen's edge.
            hold_arrow(ui.ctx(), held, self.look3.flew_from);
        }
        if !held {
            return;
        }
        keep_arrow(ui.ctx(), self.look3.flew_from);
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        // Going to where it's pressed isn't looking round.
        let moved = ui.input(|i| moved_by(&i.pointer));
        if !begins {
            self.look3.turn(moved);
        }
        let turned = super::viewport::wheel_notches(ui);
        self.scrolled += turned;
        let steps = self.scrolled.trunc();
        self.scrolled -= steps;
        let speed = i32::from(self.look3.speed) + steps as i32;
        self.look3.speed = speed.clamp(i32::from(*SPEEDS.start()), i32::from(*SPEEDS.end())) as u8;
        let (keys, faster, seconds) = ui.input(|i| {
            let both = |more, less| {
                f32::from(u8::from(i.key_down(more))) - f32::from(u8::from(i.key_down(less)))
            };
            use egui::Key;
            (
                [
                    both(Key::D, Key::A),
                    both(Key::E, Key::Q),
                    both(Key::W, Key::S),
                ],
                i.modifiers.shift,
                i.stable_dt.min(0.05),
            )
        });
        self.look3.fly(keys, faster, seconds);
        // Held still, nothing's drawn again.
        if begins || moved != egui::Vec2::ZERO || keys != [0.0; 3] {
            ui.ctx().request_repaint();
        }
    }

    /// The middle button moves the view along what's under it; Alt and a drag
    /// go round what's picked, or what's in the middle.
    fn go_round_and_along3(&mut self, ui: &egui::Ui, response: &egui::Response, view: &View3) {
        use egui::PointerButton::{Middle, Primary};
        let alt = ui.input(|i| i.modifiers.alt);
        let pressed = ui.input(|i| i.pointer.press_origin());
        if response.drag_started_by(Middle)
            && let Some(at) = pressed
        {
            self.look3.glide = None;
            self.look3.far = far_along(&self.world, view.line(at));
        }
        if response.dragged_by(Middle) {
            let by = response.drag_delta() * view.units_a_point(self.look3.far);
            let [right, up, _] = view.eye.ways;
            self.look3.at = along(along(self.look3.at, right, -by.x), up, by.y);
        }
        if response.drag_started_by(Primary) && alt {
            self.look3.glide = None;
            self.look3.round = Some(self.looked_at3(view));
        }
        if let Some(round) = self.look3.round {
            if response.dragged_by(Primary) {
                self.look3.go_round(round, response.drag_delta() * 1.5);
            } else {
                self.look3.round = None;
            }
        }
    }

    /// The wheel goes nearer what's under the mouse, or away from it: slower
    /// the nearer it is.
    fn near3(&mut self, ui: &egui::Ui, view: &View3, pointer: Option<Pos2>) {
        let turned = super::viewport::wheel_notches(ui);
        if turned == 0.0 || !turned.is_finite() {
            return;
        }
        self.look3.glide = None;
        let line = view.line(pointer.unwrap_or(view.picture.center()));
        let far = far_along(&self.world, line).clamp(0.5, 200.0);
        self.look3.at = along(self.look3.at, line.1, turned.clamp(-4.0, 4.0) * far * 0.12);
    }

    /// The middle of what's picked, or of what's in the middle of the view.
    fn looked_at3(&self, view: &View3) -> V3 {
        self.picked_middle3().map_or_else(
            || {
                let (from, way) = view.line(view.picture.center());
                along(from, way, far_along(&self.world, (from, way)))
            },
            |(middle, _)| middle,
        )
    }

    /// The middle of what's picked and how big a ball round it is.
    fn picked_middle3(&self) -> Option<(V3, f32)> {
        let mut all: Option<[V3; 2]> = None;
        for id in self.selection.ids() {
            let of = self.world.box3(*id).or_else(|| {
                let at = self.world.place3(*id)?.at;
                Some([at.map(|v| v - 0.5), at.map(|v| v + 0.5)])
            });
            let Some([low, high]) = of else {
                continue;
            };
            let [least, most] = all.get_or_insert([low, high]);
            for n in 0..3 {
                least[n] = least[n].min(low[n]);
                most[n] = most[n].max(high[n]);
            }
        }
        let [low, high] = all?;
        Some((
            [0, 1, 2].map(|n| (low[n] + high[n]) / 2.0),
            length(along(high, low, -1.0)) / 2.0,
        ))
    }

    /// Goes to what's picked, still looking the same way.
    pub(super) fn frame3(&mut self) {
        let Some((middle, round)) = self.picked_middle3() else {
            return;
        };
        let far = round / (ANGLE.to_radians() / 2.0).sin() * 1.3 + 0.3;
        let forward = self.look3.eye().ways[2];
        let (right, up) = (self.look3.right, self.look3.up);
        self.look3.far = far;
        self.look3.go(along(middle, forward, -far), right, up);
    }

    /// Whether it looks from that end of an axis already.
    fn looks_from3(&self, axis: usize, plus: bool) -> bool {
        let forward = self.look3.eye().ways[2][axis];
        if plus {
            forward < -0.999
        } else {
            forward > 0.999
        }
    }

    /// Looks from the end of an axis: `axis` 0 to 2, and whether it's the end
    /// it counts up towards.
    fn look_from3(&mut self, view: &View3, axis: usize, plus: bool) {
        let middle = self.looked_at3(view);
        let far = length(along(middle, self.look3.at, -1.0)).max(1.0);
        let (right, up) = match (axis, plus) {
            (0, true) => (-90.0, 0.0),
            (0, false) => (90.0, 0.0),
            (1, true) => (0.0, -STEEPEST),
            (1, false) => (0.0, STEEPEST),
            (_, true) => (180.0, 0.0),
            (_, false) => (0.0, 0.0),
        };
        let forward = Eye::looking(middle, right, up, Width::Angle(ANGLE)).ways[2];
        self.look3.go(along(middle, forward, -far), right, up);
    }

    /// A left drag draws a box: what has its middle in it is picked.
    fn box3_pick(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View3,
        pointer: Option<Pos2>,
        ctrl: bool,
    ) {
        let Some(now) = pointer else {
            return;
        };
        if response.drag_started_by(egui::PointerButton::Primary)
            && self.look3.round.is_none()
            && let Some(from) = ui.input(|i| i.pointer.press_origin())
        {
            self.look3.boxing = Some((from, ctrl));
        }
        let Some((from, adds)) = self.look3.boxing else {
            return;
        };
        let room = Rect::from_two_pos(from, now);
        if response.dragged_by(egui::PointerButton::Primary) {
            return;
        }
        self.look3.boxing = None;
        let inside: Vec<EntityId> = self
            .world
            .iter()
            .filter(|(id, e)| e.in3d.is_some() && !e.in_copy && !self.world.hidden(*id))
            .filter(|(id, _)| {
                let middle = self
                    .world
                    .box3(*id)
                    .map(|[low, high]| [0, 1, 2].map(|n| (low[n] + high[n]) / 2.0))
                    .or_else(|| Some(self.world.place3(*id)?.at));
                middle
                    .and_then(|at| view.screen_of(at))
                    .is_some_and(|(at, _)| room.contains(at))
            })
            .map(|(id, _)| id)
            .collect();
        if adds {
            for id in inside {
                self.selection.add(id);
            }
        } else {
            self.selection.set(inside);
        }
    }

    /// Where something new goes: on what's in the middle of the view, or ahead
    /// of it, on the quarter unit.
    pub(super) fn new_place3(&self) -> V3 {
        let eye = self.look3.eye();
        let far = self
            .world
            .met3(eye.at, eye.ways[2], None)
            .map_or(NOTHING_THERE, |met| met.far.min(4.0 * NOTHING_THERE));
        along(eye.at, eye.ways[2], far).map(|v| (v * 4.0).round() / 4.0 + 0.0)
    }
}

/// What lies over the picture.
impl Editor {
    /// The edges of the solids the model of `id` is cut into.
    fn pieces3(&self, painter: &egui::Painter, view: &View3, id: EntityId) {
        let most = self.world.cut_into3(id);
        let shell = most.and_then(|most| self.world.shell(id)?.cut_soon(most));
        let Some((cut, place)) = shell.zip(self.world.place3(id)) else {
            return;
        };
        let ink = colour::COLLIDER.gamma_multiply(0.8);
        for ends in cut.edges() {
            line3(painter, view, ends.map(|p| place.point(p)), ink);
        }
    }

    /// Everything solid near the eye, seen through what's before it, with Show ›
    /// Every collider: brighter what's awake with Show › Bodies, which shows
    /// where things touch too.
    fn solid_marks3(&mut self, ui: &egui::Ui, view: &View3) {
        let asked = self.running() && self.debugging().colliders;
        if !(self.show_colliders || self.show_bodies || asked) {
            return;
        }
        let painter = ui.painter_at(view.picture);
        for solid in self.world.solids3(view.eye.at, SOLIDS_SEEN, MOST_SOLIDS) {
            let ink = match solid.goes {
                Goes::Moved => colour::ACCENT,
                Goes::Walks => colour::SUCCESS,
                Goes::Still => colour::COLLIDER.gamma_multiply(0.5),
                Goes::Asleep if self.show_bodies => colour::COLLIDER.gamma_multiply(0.45),
                Goes::Asleep | Goes::Awake => colour::COLLIDER,
            };
            for ends in solid.lines {
                line3(&painter, view, ends, ink);
            }
        }
        if self.show_bodies && self.running() {
            for [at, out] in self.world.touches3(view.eye.at, SOLIDS_SEEN) {
                let ends = [at, along(at, out, 0.15)];
                line3(&painter, view, ends, colour::WARNING);
                if let Some((spot, _)) = view.screen_of(at) {
                    painter.circle_filled(spot, 2.0, colour::WARNING);
                }
            }
        }
    }

    /// The markers of what has no shape, what a picked camera sees, the way a
    /// picked sun shines, and the box being drawn.
    fn marks3(&self, ui: &egui::Ui, view: &View3) {
        let painter = ui.painter_at(view.picture);
        for (id, entity) in self.world.iter() {
            let Some(is) = entity.in3d.as_deref().filter(|_| !self.world.hidden(id)) else {
                continue;
            };
            if entity.joint.is_some() {
                let picked = self.selection.has(id);
                let shown = Joint3::of(&self.world, id);
                let off = entity.joint.as_deref().is_some_and(|j| j.off);
                if let Some(shown) = shown {
                    shown.draw(&painter, view, off, picked);
                }
            }
            if self.selection.has(id) {
                self.pieces3(&painter, view, id);
            }
            let has_light = is.light.is_some() && self.selection.has(id);
            let marked = is.camera.is_some() || is.sun.is_some() || is.area.is_some() || has_light;
            if !marked && is.character.is_none() {
                continue;
            }
            let Some(place) = self.world.place3(id) else {
                continue;
            };
            let ink = if self.selection.has(id) {
                colour::ACCENT
            } else {
                colour::TEXT_META.gamma_multiply(0.6)
            };
            if let Some(area) = is.area.as_deref() {
                super::area_card3d::draw(&painter, view, &place, area, ink);
            }
            if let Some(trace) = is.trace.as_deref() {
                let ends = [trace.from, trace.to].map(|p| place.point(p));
                line3(&painter, view, ends, ink);
            }
            if let Some(character) = is.character.as_deref() {
                super::character_card3d::draw(&painter, view, &place, character, ink);
            }
            if let Some(camera) = &is.camera {
                self.camera_edges3(&painter, view, &place, camera.angle, ink);
            }
            if let Some(light) = is.light.filter(|_| has_light) {
                super::light_card3d::draw(&painter, view, &place, &light, ink);
            }
            if is.sun.is_some() {
                let to = along(place.at, place.turn.0[2], SHOWN_AHEAD);
                line3(&painter, view, [place.at, to], ink);
            }
        }
        if self.pulls_parts3() {
            self.draw_parts3(ui, view);
        } else if self.uses_handles3() {
            self.draw_handles3(ui, view);
        }
        self.draw_the_line3(ui, view);
        let mut marks = self.marked3(view);
        marks.sort_by(|a, b| b.2.total_cmp(&a.2));
        for (id, at, _, icon) in marks {
            let picked = self.selection.has(id);
            let ring = if picked {
                Stroke::new(1.5, colour::ACCENT)
            } else if self.hovered == Some(id) {
                Stroke::new(1.0, colour::TEXT_BODY)
            } else {
                Stroke::new(size::LINE, colour::STRONG_LINE)
            };
            let room = Rect::from_center_size(at, egui::Vec2::splat(2.0 * MARK));
            let radius = size::radius::SMALL;
            painter.rect(room, radius, colour::PILL, ring, egui::StrokeKind::Inside);
            let ink = if picked {
                colour::ACCENT
            } else {
                colour::TEXT_BODY
            };
            let room = Rect::from_center_size(at, egui::Vec2::splat(size::ICON_SMALL));
            icons::icon(&painter, room, icon, ink);
        }
        if let Some((from, _)) = self.look3.boxing
            && let Some(now) = ui.input(|i| i.pointer.latest_pos())
        {
            painter.rect(
                Rect::from_two_pos(from, now),
                0.0,
                colour::ACCENT.gamma_multiply(0.16),
                Stroke::new(size::LINE, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// The edges of what a camera standing at `place` sees.
    fn camera_edges3(
        &self,
        painter: &egui::Painter,
        view: &View3,
        place: &Place3,
        angle: f32,
        ink: Color32,
    ) {
        let [w, h] = self.pixels.resolution.map(|n| n.max(1) as f32);
        let up = (angle.to_radians() / 2.0).tan() * SHOWN_AHEAD;
        let across = up * w / h;
        let corner = |x: f32, y: f32| {
            along(
                place.at,
                place.turn.turn([across * x, up * y, SHOWN_AHEAD]),
                1.0,
            )
        };
        let four = [
            corner(-1.0, -1.0),
            corner(-1.0, 1.0),
            corner(1.0, 1.0),
            corner(1.0, -1.0),
        ];
        for n in 0..4 {
            line3(painter, view, [place.at, four[n]], ink);
            line3(painter, view, [four[n], four[(n + 1) % 4]], ink);
        }
    }

    /// The compass, the pills and what the keys do: quiet while flying.
    fn over_view3(&mut self, ui: &mut egui::Ui, area: Rect, view: &View3) {
        let flying = self.look3.flying;
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(area));
        if flying {
            over.set_opacity(QUIET);
        }
        self.pills3(&mut over, area);
        self.compass3(&mut over, area, view);
        let foot = area.bottom() - size::TOOL_BAR_GAP;
        if flying {
            let edge = Stroke::new(1.5, colour::ACCENT);
            ui.painter()
                .rect_stroke(area, 0.0, edge, egui::StrokeKind::Inside);
            let hints = [
                ("W A S D", "fly"),
                ("E Q", "up, down"),
                ("Shift", "faster"),
                ("Wheel", "speed"),
            ];
            tool_bar::key_hints(ui, area, foot, &hints);
            self.speed_pill3(ui, area);
            return;
        }
        let mut bar = self.tool_bar3(&mut over, area);
        if self.block_tool.on {
            bar = self.block_strip3(&mut over, area, bar.top() - size::GAP);
        } else if self.draws_lines3() {
            bar = self.line_strip3(&mut over, area, bar.top() - size::GAP);
        } else if self.can_pull3() {
            bar = self.pulling_strip3(&mut over, area, bar.top() - size::GAP);
        }
        if !self.sizes.hints_off {
            let hints = [
                ("Hold right", "look and fly"),
                ("Click", "pick"),
                ("F", "go to it"),
            ];
            let hints: &[_] = if self.block_tool.on {
                self.block_hints3()
            } else if self.draws_lines3() {
                self.line_hints3()
            } else if self.pulls_parts3() {
                self.pulling_hints3()
            } else {
                &hints
            };
            tool_bar::key_hints(ui, area, bar.top() - size::GAP, hints);
        }
        self.speed_pill3(ui, area);
        self.looking_back_bar(ui, area, bar.top());
    }

    /// How it's drawn, and what's shown over it.
    fn pills3(&mut self, ui: &mut egui::Ui, area: Rect) {
        let [x, top] = [area.left(), area.top()].map(|v| v + size::OVERLAY_INSET);
        let words = Shown3::ALL
            .iter()
            .find(|(shown, ..)| *shown == self.look3.shown)
            .map_or("", |(_, name, _)| *name);
        let spot = pill_at(ui, x, top, words);
        let response = widgets::pill(ui, spot, words, true, false, "drawn pill")
            .on_hover_text("How the level's drawn here");
        egui::Popup::menu(&response).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            for (shown, name, what) in Shown3::ALL {
                let mark = if self.look3.shown == shown { "✓" } else { "" };
                if widgets::menu_row(ui, name, &format!("{what} {mark}")).clicked() {
                    self.look3.shown = shown;
                    if shown != Shown3::Lit {
                        self.look3.compares = None;
                    }
                    ui.close();
                }
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Go to what's picked", "F").clicked() {
                self.asked_command = Some(Command::Frame);
                ui.close();
            }
        });
        let spot = pill_at(ui, spot.right() + size::GAP, top, "Show");
        let response = widgets::pill(ui, spot, "Show", true, false, "show pill")
            .on_hover_text("What's drawn over the level");
        egui::Popup::menu(&response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                for (name, on) in [
                    ("Grid", &mut self.snapping.show_grid),
                    ("Every collider", &mut self.show_colliders),
                    ("Bodies", &mut self.show_bodies),
                ] {
                    let mark = if *on { "✓" } else { "" };
                    if widgets::menu_row(ui, name, mark).clicked() {
                        *on = !*on;
                    }
                }
            });
        if self.world.look.is_none() {
            self.look3.compares = None;
            return;
        }
        let wide = widgets::pill_width(ui, "Compare", false);
        let from = pos2(spot.right() + size::GAP, top);
        let spot = Rect::from_min_size(from, vec2(wide, size::PILL_H));
        let on = self.look3.compares.is_some();
        let response = widgets::pill(ui, spot, "Compare", false, on, "compare pill")
            .on_hover_text("The level with its look and without it, either side of a line");
        if response.clicked() {
            self.look3.compares = (!on).then_some(0.5);
            self.look3.shown = Shown3::Lit;
        }
    }

    /// How fast flying is, at the view's bottom right; lit while flying.
    fn speed_pill3(&mut self, ui: &egui::Ui, area: Rect) {
        let words = format!("Speed {}", self.look3.speed);
        let width = widgets::pill_width(ui, &words, true);
        let spot = Rect::from_min_size(
            pos2(
                area.right() - size::OVERLAY_INSET - width,
                area.bottom() - size::OVERLAY_INSET - size::PILL_H,
            ),
            vec2(width, size::PILL_H),
        );
        let response = widgets::pill(ui, spot, &words, true, self.look3.flying, "speed pill")
            .on_hover_text("How fast it flies; the wheel changes it too, while flying");
        egui::Popup::menu(&response).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            for speed in SPEEDS {
                let mark = if self.look3.speed == speed { "✓" } else { "" };
                let each = 1u32 << (speed - 1);
                let label = format!("Speed {speed}");
                if widgets::menu_row(ui, &label, &format!("{each} m a second {mark}")).clicked() {
                    self.look3.speed = speed;
                    ui.close();
                }
            }
        });
    }

    /// The compass at the view's top right: the axes as they lie, each end
    /// clicked looking from there.
    fn compass3(&mut self, ui: &mut egui::Ui, area: Rect, view: &View3) {
        let round = COMPASS + COMPASS_END + 2.0;
        let centre = pos2(
            area.right() - size::OVERLAY_INSET - round,
            area.top() + size::OVERLAY_INSET + round,
        );
        let room = Rect::from_center_size(centre, egui::Vec2::splat(2.0 * round));
        let response = ui.interact(room, ui.id().with("compass"), egui::Sense::click());
        let [right, up, forward] = view.eye.ways;
        let mut ends: Vec<(usize, bool, Pos2, f32)> = (0..3)
            .flat_map(|axis| [(axis, true), (axis, false)])
            .map(|(axis, plus)| {
                let by = if plus { COMPASS } else { -COMPASS };
                let at = centre + vec2(right[axis] * by, -up[axis] * by);
                (axis, plus, at, forward[axis] * by)
            })
            .collect();
        // The farthest first, so what's in front lies over it.
        ends.sort_by(|a, b| b.3.total_cmp(&a.3));
        let on = |at: Pos2| {
            let near = |end: &&(usize, bool, Pos2, f32)| end.2.distance(at) <= COMPASS_END + 1.0;
            ends.iter().rev().find(near).map(|end| (end.0, end.1))
        };
        let under = response.hover_pos().and_then(on);
        let painter = ui.painter();
        // Over a game's own sky it needs a ground of its own.
        if self.look3.shown == Shown3::Lit {
            let ground = colour::PILL.gamma_multiply(0.85);
            painter.rect_filled(room, size::radius::CONTROL, ground);
        }
        for (axis, plus, at, _) in &ends {
            let ink = axis_colour(*axis);
            let lit = under == Some((*axis, *plus));
            if lit {
                let room = Rect::from_center_size(*at, egui::Vec2::splat(2.0 * COMPASS_END));
                painter.rect_filled(room, size::radius::SMALL, colour::PRESSED);
            }
            // The line stops short of its letter.
            let to = at.lerp(centre, COMPASS_END / COMPASS);
            if *plus {
                painter.line_segment([centre, to], Stroke::new(1.5, ink));
            } else {
                painter.line_segment([centre, to], Stroke::new(1.0, ink.gamma_multiply(0.35)));
            }
            if *plus || lit {
                let letters = if *plus {
                    ["X", "Y", "Z"]
                } else {
                    ["-X", "-Y", "-Z"]
                };
                let letter = letters[*axis];
                painter.text(*at, Align2::CENTER_CENTER, letter, text::mono(), ink);
            }
        }
        let response = response.on_hover_text(match under {
            Some((axis, plus)) if self.looks_from3(axis, plus) => "Look from the other side",
            Some((0, true)) => "Look from the right",
            Some((0, false)) => "Look from the left",
            Some((1, true)) => "Look from above",
            Some((1, false)) => "Look from below",
            Some((_, true)) => "Look from ahead",
            Some((_, false)) => "Look from behind",
            None => "Which way the view looks: click an end to look from there",
        });
        if response.clicked()
            && let Some((axis, plus)) = under
        {
            let plus = plus != self.looks_from3(axis, plus);
            self.look_from3(view, axis, plus);
        }
    }
}

/// An axis's colour: across red, up green, forward blue.
pub(super) fn axis_colour(axis: usize) -> Color32 {
    [colour::AXIS_X, colour::AXIS_Y, colour::AXIS_Z][axis.min(2)]
}

/// A line through the world drawn over the picture, the part of it ahead.
pub(super) fn line3(painter: &egui::Painter, view: &View3, [a, b]: [V3; 2], ink: Color32) {
    let forward = view.eye.ways[2];
    let ahead = |p: V3| dot(forward, along(p, view.eye.at, -1.0)) - 0.06;
    let (one, other) = (ahead(a), ahead(b));
    if one <= 0.0 && other <= 0.0 {
        return;
    }
    let cut = |from: V3, to: V3, near: f32, far: f32| {
        along(from, along(to, from, -1.0), near / (near - far))
    };
    let (a, b) = match (one > 0.0, other > 0.0) {
        (false, _) => (cut(a, b, one, other), b),
        (_, false) => (a, cut(b, a, other, one)),
        _ => (a, b),
    };
    if let Some(((from, _), (to, _))) = view.screen_of(a).zip(view.screen_of(b)) {
        painter.line_segment([from, to], Stroke::new(1.0, ink));
    }
}

#[cfg(test)]
#[path = "view3d_tests.rs"]
mod tests;
