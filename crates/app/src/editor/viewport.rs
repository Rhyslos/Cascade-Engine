//! The viewport: the level drawn by the `render` crate at the game's own
//! resolution, then scaled into the view pixel-perfect or smooth. Dragging
//! with the middle or right button moves the camera and the wheel zooms
//! towards the pointer. A left click picks a sprite, a left drag moves
//! what's picked or draws a box that picks. While the game plays, the
//! keys, mouse and gamepad are handed to it.

use super::commands::Command;
use super::doc_tabs::Front;
use super::input_page::mouse_name;
use super::selection::{self, Quad};
use super::transform_tools::Tool;
use super::{BACKGROUND, Drag, Editor, Shown};
use crate::level_sprites;
use crate::ui::game_picture::{self, GamePicture};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use eframe::{egui, egui_wgpu, wgpu};
use game::input::PAD_BUTTONS;
use game::world::{EntityId, Transform};
use render::{Camera, Scaling, Target};

/// Where the game's picture is in the window, and how to go between its
/// points and the world's.
#[derive(Debug, Clone)]
pub(super) struct View {
    /// The picture's place in the window.
    pub(super) picture: egui::Rect,
    /// How many points a game pixel takes, across and up (the same both
    /// ways but for a game stretched to fill a screen).
    scale: egui::Vec2,
    /// The camera it's drawn through.
    camera: Camera,
    /// The game's resolution.
    size: [u32; 2],
}

/// What a view of the level is for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sight {
    /// Working on the level.
    Level,
    /// The game alone, on its tab.
    Game,
    /// A moment's page, with the colours it lays over the picture.
    Moment([Option<[f32; 4]>; 2]),
    /// Behind a screen on its page, fitted as given.
    Behind(render::ShapeFit),
}

impl Sight {
    /// Whether it's shown on another file's page: only looked at.
    fn on_a_page(self) -> bool {
        matches!(self, Sight::Moment(_) | Sight::Behind(_))
    }
}

impl View {
    /// The world point under a window point.
    pub(super) fn world_at(&self, at: egui::Pos2) -> [f32; 2] {
        let pixel = (at - self.picture.min) / self.scale;
        self.camera.to_world([pixel.x, pixel.y], self.size)
    }

    /// The box of the world the picture shows, in units.
    pub(super) fn seen(&self) -> level_sprites::Seen {
        let [w, h] = self.size.map(|n| n as f32);
        let [left, top] = self.camera.to_world([0.0, 0.0], self.size);
        let [right, bottom] = self.camera.to_world([w, h], self.size);
        [[left, bottom], [right, top]]
    }

    /// The window point over a world point.
    pub(super) fn screen_of(&self, world: [f32; 2]) -> egui::Pos2 {
        let [x, y] = self.camera.to_pixel(world, self.size);
        self.picture.min + egui::vec2(x * self.scale.x, y * self.scale.y)
    }
}

impl Editor {
    /// Draws the game at its own resolution, then shows that picture
    /// scaled into the viewport as the pixel settings say, with bars
    /// round it, and the scaling's switch in the corner. Dragging with the
    /// middle or right button moves the camera; the wheel zooms towards
    /// the pointer.
    pub(super) fn viewport(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
        self.run(ui);
        if self.in_3d() {
            self.viewport3(ui, gpu);
            return;
        }
        self.between.draw_at(1.0, self.camera.centre);
        self.draw_view(ui, gpu, Sight::Level);
    }

    /// The Game tab while playing: the game alone, through the game's own
    /// camera at its own size, with its screens over it, and the mouse and
    /// keys its own. Nothing is picked or moved here; Shift + Esc lets go.
    pub(super) fn game_view(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
        // A press on the game's picture takes the keys back from a field
        // typed in elsewhere (the Console's command line).
        if let Some((area, _)) = &self.game_seen
            && ui.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| area.contains(p))
            })
        {
            ui.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        // The game moves on first, its camera following what it follows;
        // only then is that camera borrowed to draw through.
        self.run(ui);
        // Drawn on the way from the last tick to the next, if asked to be.
        let on_the_way = self.game.is_some() && !self.clock.paused && self.graphics().between_ticks;
        let share = if on_the_way {
            self.clock.between()
        } else {
            1.0
        };
        if self.in_3d() {
            self.between.draw_at(share, self.camera.centre);
            self.game_view3(ui, gpu);
            return;
        }
        std::mem::swap(&mut self.camera, &mut self.game_camera);
        self.camera.zoom = self.world.zoom();
        // The camera too, so all else is seen through it where it's drawn.
        let is = self.camera.centre;
        self.between.draw_at(share, is);
        let by = self.between.camera_by();
        self.camera.centre = [is[0] + by[0], is[1] + by[1]];
        self.draw_view(ui, gpu, Sight::Game);
        self.camera.centre = is;
        std::mem::swap(&mut self.camera, &mut self.game_camera);
        if let Some((area, view)) = self.game_seen.clone() {
            self.show_pointer(ui, area, view.scale.x);
        }
    }

    /// The level in `area` as a moment's page shows it: as the game would
    /// see it, `feel` of a moment on `id` (at `place`) laid over it, shaken
    /// as on tick `tick`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_moment(
        &mut self,
        ui: &mut egui::Ui,
        gpu: &egui_wgpu::RenderState,
        area: egui::Rect,
        id: EntityId,
        place: [f32; 2],
        feel: &game::moments::Feel,
        tick: u64,
    ) {
        self.world.forget_felt();
        self.world.feel(place, Some(id), feel);
        self.world.show_moved(id, [feel.pushed, 0.0]);
        // On what the moment is shown on, closer than the game: its middle
        // is a little over its feet.
        let shift = self.world.felt_shift(tick);
        let looking = Camera {
            centre: [place[0] + shift[0], place[1] + 1.0 + shift[1]],
            zoom: self.world.zoom() * CLOSER,
            ..self.game_camera
        };
        let mine = std::mem::replace(&mut self.camera, looking);
        std::mem::swap(&mut self.particles, &mut self.moment_page.particles);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
        self.draw_view(&mut inside, gpu, Sight::Moment([feel.flash, feel.fade]));
        std::mem::swap(&mut self.particles, &mut self.moment_page.particles);
        self.camera = mine;
        self.world.forget_felt();
    }

    /// The level behind a screen on its page, as the game would show it in
    /// the window `area`, `fit` being where its picture goes there.
    pub(super) fn draw_behind(
        &mut self,
        ui: &mut egui::Ui,
        gpu: &egui_wgpu::RenderState,
        area: egui::Rect,
        fit: render::ShapeFit,
    ) {
        let per_unit = self.pixels.per_unit.max(f32::EPSILON);
        // Kept to the map as the game keeps it: by its own resolution.
        let view = self.pixels.resolution.map(|v| v as f32 / per_unit);
        let centre = if self.running() {
            Some(self.game_camera.centre)
        } else {
            self.world.first_look(view, per_unit)
        };
        let looking = Camera {
            centre: centre.unwrap_or(self.camera.centre),
            zoom: 1.0,
            ..self.game_camera
        };
        let mine = std::mem::replace(&mut self.camera, looking);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
        self.draw_view(&mut inside, gpu, Sight::Behind(fit));
        self.camera = mine;
    }

    /// The level's view, the game alone, or another page's.
    fn draw_view(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState, sight: Sight) {
        let game = !matches!(sight, Sight::Level);
        let area = ui.max_rect();
        // Cropped, the picture is bigger than the view: nothing drawn
        // past the view's edges.
        ui.set_clip_rect(area.intersect(ui.clip_rect()));
        if !sight.on_a_page() {
            self.claim_keys(ui, area, super::commands::KeysOn::Level);
        }
        let round = match &self.project {
            Some(project) if self.is_alone() || matches!(sight, Sight::Behind(_)) => {
                let [r, g, b] = project.file.window.bars.map(|v| (v * 255.0).round() as u8);
                egui::Color32::from_rgb(r, g, b)
            }
            _ => colour::APP,
        };
        let per_point = ui.ctx().pixels_per_point();
        // Playing, the game fits the view as the project says for screens
        // of another shape; editing, the view is filled (the game's frame
        // outlined by its cameras), unless the project asks for bars.
        let fill_editing = self
            .project
            .as_ref()
            .is_none_or(|p| p.file.game.fill_editor_view);
        let shapes = if matches!(sight, Sight::Moment(_)) {
            // Its room filled, whatever its shape.
            render::Shapes::ShowMore
        } else if game {
            self.pixels.shapes
        } else if fill_editing {
            render::Shapes::ShowMore
        } else {
            render::Shapes::Bars
        };
        let fit = match sight {
            Sight::Behind(fit) => fit,
            _ => self.pixels.fit_shape(
                [area.width() * per_point, area.height() * per_point],
                shapes,
            ),
        };
        let picture = egui::Rect::from_min_size(
            area.min + egui::vec2(fit.offset[0], fit.offset[1]) / per_point,
            egui::vec2(fit.size[0], fit.size[1]) / per_point,
        );
        game_picture::fill_round(ui.painter(), area, picture, round);
        // Zoomed out, the picture is drawn finer than the game's pixels,
        // as fine as the screen shows it: things then get smaller rather
        // than losing rows of their pixels. At 1× and closer it's drawn at
        // the game's own resolution, exactly as the game looks.
        let detail = match sight {
            Sight::Behind(fit) => fine_enough(&fit),
            _ => detail(self.camera.zoom, fit.scale[0].min(fit.scale[1]), game),
        };
        let [w, h] = fit.resolution;
        let size = [w * detail, h * detail];
        self.camera.pixels_per_unit = self.pixels.per_unit * detail as f32;
        let each = |s: f32| (s / detail as f32 / per_point).max(f32::EPSILON);
        let view = View {
            picture,
            scale: egui::vec2(each(fit.scale[0]), each(fit.scale[1])),
            camera: self.seen_through(),
            size,
        };
        self.load_pictures(gpu);
        let Some(slime) = self.slime else {
            return;
        };
        let seen = view.seen();
        let found = self.seen_in(seen);
        let pictures = &self.pictures;
        let shown = level_sprites::sprites(
            &self.world,
            self.game.is_none(),
            self.clock.time(),
            self.pixels.per_unit,
            Some((seen, &found)),
            [0, 1].map(|n| self.camera_moved()[n] + self.between.camera_by()[n]),
            slime,
            |key: &str, piece: Option<&str>| {
                let picture = pictures.get(key).and_then(|(picture, _)| *picture)?;
                let part = match piece {
                    None => None,
                    Some(name) => Some(self.piece_box(key, name)?),
                };
                Some((picture, part))
            },
            |picture| self.renderer.as_ref()?.picture_size(picture),
            |key: &str| self.clips_of(key),
            |key: &str| self.skeleton_of(key),
        );
        // Put in drawing order once, here: the outlines kept for clicking
        // and the renderer's own ordering then find them already in order,
        // which costs a look along the list instead of a sort.
        let mut shown = shown;
        level_sprites::recolour(&self.world, &mut shown, &self.recoloured);
        level_sprites::feel(&self.world, &mut shown);
        self.between.move_back(&self.world, &mut shown);
        shown.sort_by(|a, b| a.1.order(&b.1));
        if self.game.is_some() && !sight.on_a_page() {
            let time = self.clock.time();
            let mut trails = std::mem::take(&mut self.trails);
            trails.note(&self.world, time, &shown, |id| self.trail_frame(id, time));
            self.trails = trails;
        }
        if !sight.on_a_page() {
            let still = self.game.is_none();
            let time = if still { 0.0 } else { self.clock.time() };
            self.soft.step(&self.world, time, &seen, still);
        }
        let per_unit = self.pixels.per_unit;
        let markers = self.markers(&view, &found);
        let mut shapes = selection::in_drawing_order(
            shown
                .iter()
                .filter_map(|(id, sprite)| {
                    let whole = self.renderer.as_ref()?.picture_size(sprite.picture)?;
                    let [_, _, w, h] = render::shown_part(sprite.part, whole);
                    Some((*id, *sprite, selection::quad(sprite, [w, h], per_unit)))
                })
                .collect(),
        );
        shapes.extend(markers.iter().map(|(id, quad, _)| (*id, *quad)));
        match sight {
            Sight::Level => self.steer(ui, area, &view, &shapes),
            Sight::Game => self.point_for_game(ui, area, &view),
            Sight::Moment(_) | Sight::Behind(_) => {}
        }
        self.shapes.clone_from(&shapes);
        let filter = match self.pixels.scaling {
            // Any size, so its pixels can't all be as big as each other.
            _ if matches!(sight, Sight::Behind(_)) => wgpu::FilterMode::Linear,
            Scaling::PixelPerfect => wgpu::FilterMode::Nearest,
            Scaling::Smooth => wgpu::FilterMode::Linear,
        };
        self.prepare(gpu, size, filter);
        let looking = self.seen_through();
        let picture_of = |key: &str, piece: Option<&str>| {
            let picture = self.pictures.get(key).and_then(|(picture, _)| *picture)?;
            let part = match piece {
                None => None,
                Some(name) => Some(self.piece_box(key, name)?),
            };
            Some((picture, part))
        };
        let soft = self.square.filter(|_| !sight.on_a_page()).map(|square| {
            let time = self.clock.time();
            self.soft
                .sprites(&self.world, time, &self.between, square, picture_of)
        });
        let (Some(target), Some(renderer)) = (&self.shown, &mut self.renderer) else {
            return;
        };
        let mut sprites: Vec<_> = shown.into_iter().map(|(_, sprite)| sprite).collect();
        if let (Some(square), Some(dot)) = (self.square, self.dot) {
            if !sight.on_a_page() {
                sprites.extend(self.trails.sprites(&self.world, square));
                sprites.extend(soft.into_iter().flatten());
            }
            let pictures = &self.pictures;
            sprites.extend(self.particles.sprites_between(
                &self.world,
                self.pixels.per_unit,
                &self.between,
                1.0 / self.ticks_per_second.max(1) as f32,
                square,
                dot,
                |key| {
                    let picture = pictures.get(key).and_then(|(picture, _)| *picture)?;
                    Some((picture, renderer.picture_size(picture)?))
                },
            ));
        }
        self.worn.put_on(&mut sprites);
        // The light of the day, over everything in the level; the words and
        // screens drawn after it stay as bright as they are.
        let light = self.game.as_ref().map_or([1.0; 3], |game| game.light());
        // Lit by lights, the dark is laid over the picture once it's drawn,
        // so they shine through it; without any, everything is tinted.
        let time = self.clock.time();
        let per_unit = self.pixels.per_unit;
        let lights: Vec<render::LightShape> = match light {
            [r, g, b] if self.game.is_none() || r.min(g).min(b) >= 1.0 => Vec::new(),
            _ => self.world.lit(seen, per_unit, time),
        }
        .into_iter()
        .map(|lit| render::LightShape {
            at: lit.at,
            reach: lit.reach,
            colour: lit.colour,
            edge: lit.edge,
        })
        .collect();
        let shade = (!lights.is_empty()).then_some((light, lights.as_slice()));
        let light = if shade.is_some() { [1.0; 3] } else { light };
        level_sprites::light(&mut sprites, light);
        renderer.set_smooth_pictures(self.pixels.smooth_pictures);
        if let Some(project) = &self.project {
            renderer.set_most_sheet(project.file.graphics.biggest_sheet);
        }
        renderer.set_detail(detail as f32);
        renderer.draw(
            &gpu.device,
            &gpu.queue,
            &target.target,
            &looking,
            &sprites,
            level_sprites::lit(BACKGROUND, light),
        );
        if let Some((dark, lights)) = shade {
            let target = &target.target;
            renderer.shade(&gpu.device, &gpu.queue, target, &looking, dark, lights);
        }
        if !sight.on_a_page() {
            self.save_pictures.take(
                gpu,
                renderer,
                &looking,
                self.pixels.resolution,
                self.pixels.per_unit,
                &sprites,
                level_sprites::lit(BACKGROUND, light),
                shade,
            );
        }
        self.found_last = found.clone();
        let smooth = filter == wgpu::FilterMode::Linear;
        match &target.quick {
            Some(quick) => quick.show(ui.painter(), picture, smooth),
            None => egui::Image::new((target.texture, picture.size())).paint_at(ui, picture),
        }
        self.world_texts(ui, &view);
        if let Sight::Behind(_) = sight {
            return;
        }
        if let Sight::Moment([flash, fade]) = sight {
            lay_over(ui, picture.intersect(area), flash);
            lay_over(ui, picture.intersect(area), fade);
            return;
        }
        if game {
            let [flash, fade] = self
                .game
                .as_ref()
                .map_or([None; 2], |g| [g.flashing(), g.faded()]);
            lay_over(ui, picture.intersect(area), flash);
            self.hud(ui, &view, self.camera.zoom, fit.resolution);
            lay_over(ui, picture.intersect(area), fade);
            if !self.is_alone() {
                if self.debugging().colliders {
                    self.trace_marks(ui, &view, &found);
                    self.joint_marks(ui, &view, &found);
                }
                self.debug_overlays(ui, &view, &found, &shapes);
                self.game_pill(ui, area);
                self.looking_back_bar(ui, area, area.bottom() - size::TOOL_BAR_GAP);
            }
            return;
        }
        self.draw_grid(ui, &view);
        draw_markers(ui, &markers);
        self.camera_frames(ui, &view);
        self.hud(ui, &view, 1.0, self.pixels.resolution);
        self.zone_outlines(ui, &view, &found);
        self.area_marks(ui, &view, &found);
        self.zone_drawing(ui, &view);
        self.zone_shaping(ui, &view);
        self.light_ring(ui, &view);
        self.ribbon_line(ui, &view);
        self.trace_marks(ui, &view, &found);
        self.joint_marks(ui, &view, &found);
        self.sound_rings(ui, &view);
        self.collider_handles(ui, &view);
        self.end_handles(ui, &view);
        self.camera_area_boxes(ui, &view);
        self.path_lines(ui, &view);
        self.follower_marks(ui, &view);
        self.jump_arc(ui, &view);
        self.outlines(ui, &view, &shapes);
        self.draw_gizmo(ui, &view, &shapes);
        self.paint_outline(ui, &view);
        self.draw_scatter_ring(ui, &view);
        self.frame_rate(ui, view.picture);
        self.view_pills(ui, area);
        let tool_bar = self.tool_bar(ui, area);
        let paint_bar = self.paint_bar(ui, area, tool_bar.top());
        let above = paint_bar.unwrap_or(tool_bar).top();
        self.broken_bar(ui, area, above);
        self.looking_back_bar(ui, area, above);
    }

    /// The entities seen within `seen`, found through the level's grid of
    /// what's where, each with the box its look and tile map take.
    fn seen_in(&mut self, seen: level_sprites::Seen) -> Vec<EntityId> {
        let (pictures, renderer, library) = (&self.pictures, &self.renderer, &self.library);
        let clips_files = &self.clips_files;
        let per_unit = self.pixels.per_unit;
        let placeholder = renderer
            .as_ref()
            .zip(self.slime)
            .and_then(|(r, slime)| r.picture_size(slime))
            .unwrap_or([1, 1]);
        let size_of = |key: &str, piece: Option<&str>| {
            let picture = pictures.get(key)?.0?;
            let whole = renderer.as_ref()?.picture_size(picture)?;
            let part = match piece {
                None => None,
                Some(name) => {
                    let id = crate::library::AssetId::parse(key)?;
                    Some(library.as_ref()?.piece_box(&id, name)?)
                }
            };
            let [_, _, w, h] = render::shown_part(part, whole);
            Some([w, h])
        };
        let clips_of = |key: &str| clips_files.get(key)?.0.as_ref();
        let skeleton_files = &self.skeleton_files;
        let skeleton_of = |key: &str| skeleton_files.get(key)?.0.as_ref();
        self.world.seen_in(
            level_sprites::looked_for(seen),
            self.sights_stamp,
            |_, entity, placed| {
                level_sprites::area_of(
                    entity,
                    placed,
                    per_unit,
                    size_of,
                    placeholder,
                    clips_of,
                    skeleton_of,
                )
            },
        )
    }

    /// The markers for the entities seen with nothing to see: each with
    /// its box for picking, the same size on screen at any zoom, and
    /// where it's drawn.
    fn markers(&self, view: &View, found: &[EntityId]) -> Vec<(EntityId, Quad, egui::Pos2)> {
        let [a, b] = [
            view.world_at(egui::pos2(0.0, 0.0)),
            view.world_at(egui::pos2(1.0, 0.0)),
        ];
        let per_point = (b[0] - a[0]).abs().max(f32::EPSILON);
        let reach = size::MARKER / 2.0 * per_point;
        found
            .iter()
            .filter(|id| self.world.get(**id).is_some_and(level_sprites::is_empty))
            .filter_map(|id| {
                let [x, y] = self.world.world_transform(*id)?.position;
                let quad = [
                    [x - reach, y - reach],
                    [x + reach, y - reach],
                    [x + reach, y + reach],
                    [x - reach, y + reach],
                ];
                Some((*id, quad, view.screen_of([x, y])))
            })
            .collect()
    }

    /// The camera the game is drawn through: on whole pixels when
    /// pixel-perfect.
    pub(super) fn seen_through(&self) -> Camera {
        match self.pixels.scaling {
            Scaling::PixelPerfect => self.camera.snapped(),
            Scaling::Smooth => self.camera,
        }
    }

    /// Moves the game's clock on by the time since the last frame, and
    /// runs the ticks it gives: game code runs once each.
    pub(super) fn run(&mut self, ui: &egui::Ui) {
        let real = ui.input(|i| i.unstable_dt);
        self.feed(ui);
        let behind = !ui.input(|i| i.focused);
        let away = self.keep_away(behind);
        let ticks = if self.running() && !away {
            let speed = self.game.as_ref().map_or(1.0, |game| game.speed());
            self.clock.speed = speed;
            if !self.clock.paused
                && let Some(game) = &mut self.game
            {
                game.time_passed(f64::from(real));
            }
            let frames = if behind { self.graphics().most_away } else { 0 };
            self.clock.advance_drawn(f64::from(real), frames)
        } else {
            0
        };
        self.run_ticks(ticks);
        if self.running() && !self.clock.paused {
            ui.ctx().request_repaint();
        }
    }

    /// Hands the game the keys, mouse buttons and gamepad while it plays,
    /// its tab is in front and the window has focus; otherwise lets
    /// everything go, so no key stays stuck down.
    fn feed(&mut self, ui: &egui::Ui) {
        let (events, focused) = ui.input(|i| (i.events.clone(), i.focused));
        // Typing in a field (the Console's command line) never reaches the
        // game: it has the keys until the game is clicked again.
        let pad_only = !focused && self.hears_gamepad_away();
        if !self.running()
            || self.clock.paused
            || !(focused || pad_only)
            || self.front() != Front::Game
            || ui.ctx().text_edit_focused()
        {
            self.devices.release_all();
            self.hold_mouse(ui, false);
            return;
        }
        self.hold_mouse(ui, !pad_only);
        if pad_only {
            self.devices.release_keys();
        }
        // Tab goes to the editor's own buttons, where Enter would press one.
        ui.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        let used = events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. }
            )
        });
        // Where the game's picture was last frame: the mouse is placed in
        // the world as each event comes, before the game's ticks run, so a
        // quick click counts where it was clicked, and a click outside the
        // picture (on Stop, a tab) never reaches the game.
        let seen = self.game_seen.clone();
        let inside = |at: egui::Pos2| seen.as_ref().filter(|(area, _)| area.contains(at));
        for event in events {
            match event {
                egui::Event::Key {
                    key,
                    pressed,
                    repeat: false,
                    ..
                } => self.devices.set(key.name(), pressed),
                egui::Event::Key {
                    key, pressed: true, ..
                } => self.devices.again(key.name()),
                egui::Event::Text(letters)
                | egui::Event::Paste(letters)
                | egui::Event::Ime(egui::ImeEvent::Commit(letters)) => {
                    self.devices.type_in(game::typing::Typed::Letters(letters));
                }
                egui::Event::PointerMoved(at) if self.in_3d() => {
                    if let Some(at) = self.held_mouse.place_of(at) {
                        self.devices.set_pointer(at);
                    }
                }
                egui::Event::PointerMoved(at) => {
                    if let Some((_, view)) = inside(at) {
                        self.devices.set_pointer(view.world_at(at));
                    }
                }
                egui::Event::PointerButton {
                    button,
                    pressed,
                    pos,
                    ..
                } => {
                    let Some(name) = mouse_name(button) else {
                        continue;
                    };
                    if self.in_3d() {
                        if let Some(at) = self.held_mouse.place_of(pos) {
                            self.devices.set_pointer(at);
                        }
                        if !pressed || self.held_mouse.hears(pos) {
                            self.devices.set(name, pressed);
                        }
                        continue;
                    }
                    match inside(pos) {
                        Some((_, view)) => {
                            self.devices.set_pointer(view.world_at(pos));
                            self.devices.set(name, pressed);
                        }
                        // Let go outside: the game still hears it come up.
                        None if !pressed => self.devices.set(name, false),
                        None => {}
                    }
                }
                _ => {}
            }
        }
        let pad = self
            .gamepads
            .read(self.trigger_counts())
            .unwrap_or_default();
        for button in PAD_BUTTONS {
            self.devices
                .set(&format!("Pad {button}"), pad.buttons.contains(button));
        }
        self.devices.set_sticks(pad.sticks);
        self.pointer_use.used(used, pad.buttons.len(), pad.sticks);
    }

    /// The mouse over `area`: a left click picks what's under it (with
    /// Ctrl, adds or takes it away), a left drag on a sprite moves what's
    /// picked and on nothing draws a box that picks what's wholly inside
    /// it; dragging with the middle or right button moves the camera, and
    /// the wheel zooms towards the pointer. `shapes` are the sprites'
    /// outlines, back to front.
    fn steer(&mut self, ui: &egui::Ui, area: egui::Rect, view: &View, shapes: &[(EntityId, Quad)]) {
        let response = ui.interact(
            area,
            ui.id().with("viewport"),
            egui::Sense::click_and_drag(),
        );
        let ctrl = ui.input(|i| i.modifiers.command);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        // A file carried from the Library is never painted with.
        let carrying =
            egui::DragAndDrop::has_payload_of_type::<super::library_panel::Dragged>(ui.ctx());
        let scattering = !carrying && self.scatter_in_view(ui, &response, view);
        let painting = !carrying && !scattering && self.paint_in_view(ui, &response, view);
        let drawing = !painting
            && (scattering
                || self.light_in_view(ui, &response, view)
                || self.sound_in_view(ui, &response, view)
                || self.path_in_view(ui, &response, view, shapes)
                || self.camera_area_in_view(ui, &response, view, shapes)
                || self.draw_zone_in_view(&response, view)
                || self.shape_zone_in_view(ui, &response, view, shapes)
                || self.drag_ends_in_view(ui, &response, view, shapes)
                || self.shape_collider_in_view(ui, &response, view, shapes)
                || self.pick_by_line(ui, &response, view, shapes));
        if !painting && !drawing {
            self.pick_and_move(ui, &response, view, shapes, ctrl, pointer);
            let on = response
                .interact_pointer_pos()
                .filter(|at| view.picture.contains(*at))
                .and_then(|at| selection::pick(shapes, view.world_at(at)));
            self.entity_clicks(&response, on);
        }
        // What a click would pick, while the mouse rests over the picture
        // and nothing is being dragged, painted or drawn.
        let busy = painting || drawing || response.dragged() || ui.input(|i| i.pointer.any_down());
        self.hovered = pointer
            .filter(|at| !busy && response.hovered() && view.picture.contains(*at))
            .and_then(|at| selection::pick(shapes, view.world_at(at)));
        self.pan_and_zoom(ui, &response, view, pointer, painting);
        self.drop_from_library(ui, &response, view, pointer);
    }

    /// A file dragged from the Library and let go over the picture: a
    /// picture, a tile map or an entity file placed where it lands, code
    /// put on the entity under it. Whatever tool is in hand, painting
    /// tiles too.
    fn drop_from_library(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        pointer: Option<egui::Pos2>,
    ) {
        if response.hovered()
            && ui.input(|i| i.pointer.any_released())
            && let Some(dragged) =
                egui::DragAndDrop::take_payload::<super::library_panel::Dragged>(ui.ctx())
            && let Some(at) = pointer
            && view.picture.contains(at)
        {
            let mut place = view.world_at(at);
            // It lands as a move would: on the snap's step (a picture's
            // left edge on it too), or on a whole pixel when pixel-perfect.
            let pixel = (self.pixels.scaling == Scaling::PixelPerfect)
                .then(|| 1.0 / self.pixels.per_unit.max(f32::EPSILON));
            if let Some(step) = self.snapping.step(self.pixels.per_unit).or(pixel) {
                let half = match dragged.kind {
                    crate::library::Kind::Picture => dragged
                        .id
                        .as_ref()
                        .and_then(|key| self.picture_units(key.as_str(), None))
                        .map_or(0.0, |[w, _]| w / 2.0),
                    _ => 0.0,
                };
                place = selection::snapped(place, step, half);
            }
            match dragged.kind {
                crate::library::Kind::TileMap => self.place_tile_map(&dragged, place),
                crate::library::Kind::Picture => self.place_picture(&dragged, place),
                crate::library::Kind::Entity | crate::library::Kind::Sprite => {
                    self.place_copy(&dragged, place);
                }
                // Code goes on the entity under the pointer as a
                // component.
                crate::library::Kind::Code | crate::library::Kind::Flow => {
                    if let Some(id) = selection::pick(&self.shapes, view.world_at(at)) {
                        self.drop_code(id, &dragged.path);
                    }
                }
                // A sound goes on the entity under the pointer, or on one of
                // its own.
                crate::library::Kind::MadeSound | crate::library::Kind::Sound => {
                    let onto = selection::pick(&self.shapes, view.world_at(at));
                    self.drop_sound(&dragged, onto, place);
                }
                // Levels, clips and folders aren't placed in a level.
                _ => {}
            }
        }
    }

    /// The mouse over the Game tab's `area`: the game's own, for game
    /// code's `Input.pointer()`. It takes the clicks, so nothing behind it
    /// hears them.
    fn point_for_game(&mut self, ui: &egui::Ui, area: egui::Rect, view: &View) {
        ui.interact(
            area,
            ui.id().with("game view"),
            egui::Sense::click_and_drag(),
        );
        self.game_seen = Some((area, view.clone()));
        if let Some(at) = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| area.contains(*p))
        {
            self.devices.set_pointer(view.world_at(at));
        }
    }

    /// A right-click on an entity picks it and opens its menu, the same as
    /// its Level row's; a double-click opens the file of a copy, or frames
    /// any other entity. `on` is the one under the click.
    pub(super) fn entity_clicks(&mut self, response: &egui::Response, on: Option<EntityId>) {
        if response.secondary_clicked() {
            self.level.view_menu = on;
            if let Some(id) = self.level.view_menu
                && !self.selection.has(id)
            {
                self.selection.only(id);
            }
        }
        if let Some(id) = self.level.view_menu {
            let mut command = None;
            let shown = response.context_menu(|ui| self.entity_menu(ui, id, &mut command));
            if shown.is_none() {
                self.level.view_menu = None;
            }
            if command.is_some() {
                self.asked_command = command;
            }
        }
        if response.double_clicked_by(egui::PointerButton::Primary)
            && let Some(id) = on
        {
            self.selection.only(id);
            let copy = self
                .world
                .get(id)
                .is_some_and(|e| e.link.is_some() && !e.in_copy);
            self.asked_command = Some(if copy {
                Command::OpenCopyFile
            } else {
                Command::Frame
            });
        }
    }

    /// A left click picks, a left drag moves or draws a box that picks.
    fn pick_and_move(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
        ctrl: bool,
        pointer: Option<egui::Pos2>,
    ) {
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
        {
            let hit = view
                .picture
                .contains(at)
                .then(|| selection::pick(shapes, view.world_at(at)))
                .flatten();
            self.selection.click(hit, ctrl);
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            let from = view.world_at(origin);
            let hit = view
                .picture
                .contains(origin)
                .then(|| selection::pick(shapes, from))
                .flatten();
            // A tool's handle first; then, unless only picking, what's
            // under the pointer moves; otherwise a box.
            let on_handle = self.start_on_handle(view, shapes, origin);
            self.dragging = Some(match (on_handle, hit) {
                (Some(drag), _) => drag,
                (None, Some(id)) if self.tool != Tool::Select => {
                    if !self.selection.has(id) {
                        self.selection.click(Some(id), ctrl);
                    }
                    Drag::Moving {
                        from,
                        starts: selection::starts(&self.world, self.selection.ids()),
                        axis: None,
                    }
                }
                _ => Drag::Boxing { from, ctrl },
            });
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(now) = pointer
        {
            self.turn_or_size(now, ctrl);
        }
        match (&self.dragging, pointer) {
            (Some(Drag::Moving { from, starts, axis }), Some(now))
                if response.dragged_by(egui::PointerButton::Primary) =>
            {
                let to = view.world_at(now);
                let mut by = [to[0] - from[0], to[1] - from[1]];
                if let Some(axis) = axis {
                    by[1 - axis] = 0.0;
                }
                let by = self.snapping.locked(by);
                let step = self.snapping.step(self.pixels.per_unit);
                let halves: Vec<(EntityId, f32)> = starts
                    .iter()
                    .map(|(id, _)| (*id, self.half_width(*id)))
                    .collect();
                selection::move_from(&mut self.world, starts, by, step, |id| {
                    halves
                        .iter()
                        .find(|(h, _)| *h == id)
                        .map_or(0.0, |(_, half)| *half)
                });
            }
            _ => {}
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            match self.dragging.take() {
                Some(Drag::Moving { starts, .. }) => {
                    let moved: Vec<EntityId> = starts.iter().map(|(id, _)| *id).collect();
                    let changed = starts.iter().any(|(id, start)| {
                        self.world.local(*id).is_some_and(|l| l.position != *start)
                    });
                    if changed {
                        let name = selection::step_name(&self.world, "Move", &moved);
                        self.commit(&name);
                    }
                }
                Some(Drag::Turning { starts, .. }) => {
                    let ids: Vec<EntityId> = starts.iter().map(|s| s.id).collect();
                    let changed = starts.iter().any(|s| {
                        self.world
                            .local(s.id)
                            .is_some_and(|l| l.rotation != s.rotation)
                    });
                    if changed {
                        let name = selection::step_name(&self.world, "Turn", &ids);
                        self.commit(&name);
                    }
                }
                Some(Drag::Sizing { starts, .. }) => {
                    let ids: Vec<EntityId> = starts.iter().map(|s| s.id).collect();
                    let changed = starts
                        .iter()
                        .any(|s| self.world.local(s.id).is_some_and(|l| l.scale != s.scale));
                    if changed {
                        let name = selection::step_name(&self.world, "Resize", &ids);
                        self.commit(&name);
                    }
                }
                Some(Drag::Boxing { from, ctrl }) => {
                    if let Some(now) = pointer {
                        let found = selection::inside_box(shapes, from, view.world_at(now));
                        if ctrl {
                            for id in found {
                                self.selection.add(id);
                            }
                        } else {
                            self.selection.set(found);
                        }
                    }
                }
                None => {}
            }
        }
        if let (Some(Drag::Boxing { from, .. }), Some(now)) = (&self.dragging, pointer) {
            let rect = egui::Rect::from_two_pos(view.screen_of(*from), now);
            ui.painter().rect(
                rect,
                0.0,
                crate::ui::theme::mix(colour::ACCENT, colour::VIEWPORT, 0.16),
                egui::Stroke::new(size::LINE, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        // The Links tab's handle, dropped on an entity: the link being made
        // goes to it.
        if response.hovered()
            && ui.input(|i| i.pointer.any_released())
            && let Some(at) = pointer
            && view.picture.contains(at)
            && let Some(id) = selection::pick(&self.shapes, view.world_at(at))
            // Only looked at first: taking a payload takes it whatever it is.
            && egui::DragAndDrop::has_payload_of_type::<super::links_tab::LinkDrag>(ui.ctx())
            && let Some(drag) =
                egui::DragAndDrop::take_payload::<super::links_tab::LinkDrag>(ui.ctx())
        {
            self.dropped_link_on(*drag, id);
        }
    }

    /// Dragging with the middle button (or the right, unless painting,
    /// where it empties cells) moves the camera; the wheel zooms towards
    /// the pointer. A picture dropped from the Library is placed.
    fn pan_and_zoom(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        pointer: Option<egui::Pos2>,
        painting: bool,
    ) {
        let held = response.dragged_by(egui::PointerButton::Middle)
            || (!painting && response.dragged_by(egui::PointerButton::Secondary));
        if held {
            let by = response.drag_delta() / view.scale;
            self.camera.drag([by.x, by.y]);
        }
        if !response.hovered() {
            self.scrolled = 0.0;
            return;
        }
        self.scrolled += wheel_notches(ui);
        if !self.scrolled.is_finite() {
            self.scrolled = 0.0;
        }
        let steps = self.scrolled.trunc();
        if steps == 0.0 {
            return;
        }
        self.scrolled -= steps;
        let pointer = pointer.unwrap_or(view.picture.center());
        let at = (pointer - view.picture.min) / view.scale;
        self.camera.zoom_at(steps as i32, [at.x, at.y], view.size);
    }

    /// Each trigger zone among the entities `seen`, while stopped and while
    /// playing, in teal: its box, circle or freeform outline, solid when
    /// its entity is picked (a box or circle over a faint fill), dashed
    /// when not.
    fn zone_outlines(&self, ui: &egui::Ui, view: &View, seen: &[EntityId]) {
        use game::zones::Placed;
        let painter = ui.painter().with_clip_rect(view.picture);
        for id in seen {
            let Some(zone) = self.world.get(*id).and_then(|e| e.zone.as_ref()) else {
                continue;
            };
            let Some(placed) = self.world.world_transform(*id) else {
                continue;
            };
            let picked = self.selection.has(*id);
            // Its outline on the screen, going round, the first point again
            // at the end.
            let ring: Vec<egui::Pos2> = match zone.placed(&placed) {
                Placed::Box([[x0, y0], [x1, y1]]) => {
                    [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]]
                        .map(|p| view.screen_of(p))
                        .to_vec()
                }
                Placed::Circle([x, y], r) => (0..=CIRCLE_STEPS)
                    .map(|n| {
                        let turn = std::f32::consts::TAU * n as f32 / CIRCLE_STEPS as f32;
                        view.screen_of([x + r * turn.cos(), y + r * turn.sin()])
                    })
                    .collect(),
                Placed::Outline(points) => points
                    .iter()
                    .chain(points.first())
                    .map(|p| view.screen_of(*p))
                    .collect(),
            };
            if ring.len() < 2 {
                continue;
            }
            let corner = ring
                .iter()
                .fold(ring[0], |c, p| egui::pos2(c.x.min(p.x), c.y.min(p.y)));
            self.layer_label(&painter, corner, zone.layers, colour::ZONE);
            if !picked {
                painter.extend(egui::Shape::dashed_line(
                    &ring,
                    egui::Stroke::new(1.0, colour::ZONE),
                    5.0,
                    4.0,
                ));
                continue;
            }
            // A box or a circle is filled; an outline that bends inward
            // can't be filled as one shape, so it's only drawn round.
            let fill = if matches!(zone.shape, game::zones::ZoneShape::Freeform { .. }) {
                egui::Color32::TRANSPARENT
            } else {
                colour::ZONE.gamma_multiply(0.12)
            };
            painter.add(egui::Shape::convex_polygon(
                ring[..ring.len() - 1].to_vec(),
                fill,
                egui::Stroke::NONE,
            ));
            painter.add(egui::Shape::line(
                ring,
                egui::Stroke::new(1.5, colour::ZONE),
            ));
        }
    }

    /// The picked sprites' outlines, in the accent.
    fn outlines(&self, ui: &egui::Ui, view: &View, shapes: &[(EntityId, Quad)]) {
        let painter = ui.painter().with_clip_rect(view.picture);
        for id in self.selection.ids() {
            if self.world.get(*id).is_some_and(|e| e.tiles.is_some()) {
                self.map_outline(ui, view, *id);
                self.value_overlay(ui, view, *id);
            }
        }
        for (id, quad) in shapes {
            let map = self.world.get(*id).is_some_and(|e| e.tiles.is_some());
            let picked = self.selection.has(*id);
            let hovered = self.hovered == Some(*id);
            if !(picked || hovered) || map {
                continue;
            }
            let points: Vec<egui::Pos2> = quad.iter().map(|p| view.screen_of(*p)).collect();
            let stroke = if picked {
                egui::Stroke::new(1.5, colour::ACCENT)
            } else {
                egui::Stroke::new(1.0, colour::HOVER_OUTLINE)
            };
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        self.sort_lines(&painter, view, shapes);
        self.collider_outlines(&painter, view, shapes);
        if self.traces_shown() && self.running() {
            trace_lines(&painter, view, &self.traces, self.clock.ticks());
        }
    }

    /// The sort line of each picked entity that has a sort point, on a
    /// layer sorted by where things stand: dashed across its picture, at
    /// the height it's sorted by, so a house's line can be put at its
    /// front wall.
    fn sort_lines(&self, painter: &egui::Painter, view: &View, shapes: &[(EntityId, Quad)]) {
        for (id, quad) in shapes {
            if !self.selection.has(*id) {
                continue;
            }
            let Some(place) = self.world.draw_place(*id) else {
                continue;
            };
            if !place.by_feet || place.sort_point == 0.0 || place.head != *id {
                continue;
            }
            let Some(placed) = self.world.world_transform(*id) else {
                continue;
            };
            let y = placed.position[1] + place.sort_point;
            let left = quad.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
            let right = quad.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
            let ends = [view.screen_of([left, y]), view.screen_of([right, y])];
            painter.extend(egui::Shape::dashed_line(
                &ends,
                egui::Stroke::new(1.5, colour::ACCENT),
                6.0,
                4.0,
            ));
            painter.text(
                ends[1] + egui::vec2(4.0, 0.0),
                egui::Align2::LEFT_CENTER,
                "Sort point",
                crate::ui::theme::text::small(),
                colour::ACCENT,
            );
        }
    }

    /// In the Game tab while playing, what Project settings › While playing
    /// asks for: colliders and zones with their layers, line traces,
    /// paths and camera areas, and the frame rate.
    fn debug_overlays(
        &self,
        ui: &egui::Ui,
        view: &View,
        found: &[EntityId],
        shapes: &[(EntityId, Quad)],
    ) {
        if !self.running() {
            return;
        }
        let debug = self.debugging();
        let painter = ui.painter().with_clip_rect(view.picture);
        if debug.colliders {
            self.zone_outlines(ui, view, found);
            self.collider_outlines(&painter, view, shapes);
        }
        if self.traces_shown() {
            trace_lines(&painter, view, &self.traces, self.clock.ticks());
        }
        if debug.paths_and_areas {
            self.camera_area_boxes(ui, view);
            self.path_lines(ui, view);
        }
        self.frame_rate(ui, view.picture);
    }

    /// The frames a second the editor draws, at the view's top left, while
    /// playing with Project settings › While playing › Show the frame rate.
    pub(super) fn frame_rate(&self, ui: &egui::Ui, picture: egui::Rect) {
        if !self.running() || !self.debugging().frame_rate {
            return;
        }
        let seconds = ui.input(|i| i.stable_dt);
        let shown = if seconds > 0.0 {
            format!("{:.0} fps", 1.0 / seconds)
        } else {
            "– fps".to_string()
        };
        let at = picture.left_top() + egui::vec2(size::GAP, size::GAP);
        ui.painter().text(
            at,
            egui::Align2::LEFT_TOP,
            shown,
            text::mono(),
            colour::TEXT_EMPHASIS,
        );
    }

    /// While playing with Project settings › While playing › Show colliders
    /// and zones, the layers a collider or zone is on, over its top left
    /// corner `at`.
    fn layer_label(
        &self,
        painter: &egui::Painter,
        at: egui::Pos2,
        layers: u16,
        ink: egui::Color32,
    ) {
        if !(self.running() && self.debugging().colliders) {
            return;
        }
        // The project's names read in place: no copy of them per label.
        let names: &[String] = self.project.as_ref().map_or(&[], |p| &p.file.layers);
        painter.text(
            at - egui::vec2(0.0, 1.0),
            egui::Align2::LEFT_BOTTOM,
            layer_words(layers, names),
            text::small(),
            ink,
        );
    }

    /// Each entity's text in the world, over the game's picture: centred
    /// on its place, as big as its size in the game's pixels at its size
    /// and the camera's zoom, turned with it, in its colour times its
    /// look's tint. Hidden ones, and those under a hidden parent, aren't
    /// drawn.
    fn world_texts(&self, ui: &egui::Ui, view: &View) {
        let painter = ui.painter().with_clip_rect(view.picture);
        let per_unit = self.pixels.per_unit.max(1.0);
        for (id, entity) in self.world.iter() {
            let Some(text) = &entity.text else {
                continue;
            };
            if text.words.is_empty() || (self.game.is_some() && self.world.hidden(id)) {
                continue;
            }
            let Some(placed) = self.world.world_transform(id) else {
                continue;
            };
            // Its middle, moved from the entity's place by its offset,
            // turning and growing with it.
            let mut placed = placed;
            placed.rotation += self.between.turn(&self.world, id);
            let by = self.between.shift(&self.world, id);
            let middle = placed.then(&Transform::at(text.offset)).position;
            let middle = [middle[0] + by[0], middle[1] + by[1]];
            let at = view.screen_of(middle);
            let up = middle[1] + text.size / per_unit * placed.scale;
            let height = (view.screen_of([middle[0], up]) - at).length();
            if !(1.0..=4_000.0).contains(&height) {
                continue;
            }
            let tint = entity.look.as_ref().map_or([1.0; 4], |look| look.tint);
            let [r, g, b, a] = [0, 1, 2, 3]
                .map(|n| ((text.colour[n] * tint[n]).clamp(0.0, 1.0) * 255.0).round() as u8);
            let ink = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
            let galley =
                painter.layout_no_wrap(text.words.clone(), egui::FontId::proportional(height), ink);
            // Turned about its middle: the galley turns about its corner,
            // so the corner goes where the middle's half size turned puts it.
            let angle = -placed.rotation;
            let half = galley.size() / 2.0;
            let (sin, cos) = angle.sin_cos();
            let turned = egui::vec2(half.x * cos - half.y * sin, half.x * sin + half.y * cos);
            let mut shape = egui::epaint::TextShape::new(at - turned, galley, ink);
            shape.angle = angle;
            painter.add(shape);
        }
    }

    /// Each camera's frame, while stopped: the game's picture round its
    /// place, what the game shows looking through it. The active camera's
    /// in the accent, the others quieter. While playing, the view looks
    /// through the active camera instead, so none is drawn.
    fn camera_frames(&self, ui: &egui::Ui, view: &View) {
        if self.running() {
            return;
        }
        let per_unit = self.pixels.per_unit.max(1.0);
        let [w, h] = self.pixels.resolution;
        let half = [w as f32 / per_unit / 2.0, h as f32 / per_unit / 2.0];
        let active = self.world.active_camera();
        let painter = ui.painter_at(view.picture);
        for (id, entity) in self.world.iter() {
            if entity.camera.is_none() {
                continue;
            }
            let Some(placed) = self.world.world_transform(id) else {
                continue;
            };
            let [x, y] = placed.position;
            let rect = egui::Rect::from_two_pos(
                view.screen_of([x - half[0], y + half[1]]),
                view.screen_of([x + half[0], y - half[1]]),
            );
            let stroke = if Some(id) == active {
                egui::Stroke::new(1.5, colour::ACCENT)
            } else {
                egui::Stroke::new(1.0, colour::TEXT_META)
            };
            painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
        }
    }

    /// The colliders of what's picked, and with Show › Every collider
    /// of everything on screen (`shapes`), outlined: upright, as they
    /// block, the top edge of a one-way one drawn heavier, the side it
    /// blocks from. A tile map's collider is its cells, outlined already.
    fn collider_outlines(&self, painter: &egui::Painter, view: &View, shapes: &[(EntityId, Quad)]) {
        let mut ids: Vec<EntityId> = self.selection.ids().to_vec();
        if self.show_colliders || self.show_bodies || (self.running() && self.debugging().colliders)
        {
            ids.extend(
                shapes
                    .iter()
                    .map(|(id, _)| *id)
                    .filter(|id| !self.selection.has(*id)),
            );
        }
        for id in &ids {
            let Some(entity) = self.world.get(*id) else {
                continue;
            };
            let Some(collider) = &entity.collider else {
                continue;
            };
            let Some(placed) = self.world.world_transform(*id) else {
                continue;
            };
            // A line: drawn as a one-way platform's top is, a dot at each
            // point.
            if let game::colliders::Shape::Line { points } = &collider.shape {
                let on_screen: Vec<egui::Pos2> = game::colliders::line_points(&placed, points)
                    .into_iter()
                    .map(|p| view.screen_of(p))
                    .collect();
                painter.add(egui::Shape::line(
                    on_screen.clone(),
                    egui::Stroke::new(2.5, colour::COLLIDER),
                ));
                if let Some(first) = on_screen.first() {
                    self.layer_label(painter, *first, collider.layers, colour::COLLIDER);
                }
                for at in on_screen {
                    painter.circle_filled(at, 2.5, colour::COLLIDER);
                }
                continue;
            }
            let ink = self.collider_ink(entity);
            let (size, offset) = match collider.shape {
                game::colliders::Shape::Box { size, offset }
                    if !collider.turns && collider.rounded == 0.0 =>
                {
                    (size, offset)
                }
                _ => {
                    self.shape_outline(painter, view, &placed, collider, ink);
                    continue;
                }
            };
            let [[x0, y0], [x1, y1]] = game::colliders::box_area(&placed, size, offset);
            let rect = egui::Rect::from_two_pos(view.screen_of([x0, y1]), view.screen_of([x1, y0]));
            let (line, top) = if collider.one_way {
                (0.75, 2.5)
            } else {
                (1.25, 1.25)
            };
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(line, ink),
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [rect.left_top(), rect.right_top()],
                egui::Stroke::new(top, ink),
            );
            self.layer_label(painter, rect.left_top(), collider.layers, ink);
        }
        if self.show_bodies && self.running() {
            for (at, out, _) in self.world.body_touches() {
                let from = view.screen_of(at);
                if !view.picture.contains(from) {
                    continue;
                }
                let way = view.screen_of([at[0] + out[0], at[1] + out[1]]) - from;
                let tip = from + way.normalized() * 10.0;
                let line = egui::Stroke::new(1.5, colour::WARNING);
                painter.line_segment([from, tip], line);
                painter.circle_filled(from, 2.0, colour::WARNING);
            }
        }
    }

    /// The colour a collider of `entity` is outlined in: fainter while it's
    /// switched off, or its body sleeps with Show › Bodies.
    fn collider_ink(&self, entity: &game::world::Entity) -> egui::Color32 {
        if entity.blocking().is_none() {
            return colour::COLLIDER.gamma_multiply(0.25);
        }
        let sleeps = entity.body.as_deref().is_some_and(|b| b.asleep);
        if self.show_bodies && sleeps {
            colour::COLLIDER.gamma_multiply(0.45)
        } else {
            colour::COLLIDER
        }
    }

    /// Outlines a `collider` that isn't an upright box or a line, its entity
    /// standing at `placed`: a circle with a line from its middle, so its
    /// turning is seen.
    fn shape_outline(
        &self,
        painter: &egui::Painter,
        view: &View,
        placed: &Transform,
        collider: &game::colliders::Collider,
        ink: egui::Color32,
    ) {
        let Some(outline) = game::colliders::outline(placed, collider) else {
            return;
        };
        for hole in game::colliders::holes(placed, collider) {
            let hole = hole.into_iter().map(|p| view.screen_of(p)).collect();
            painter.add(egui::Shape::closed_line(hole, egui::Stroke::new(1.25, ink)));
        }
        let mut on_screen: Vec<egui::Pos2> =
            outline.into_iter().map(|p| view.screen_of(p)).collect();
        let Some(first) = on_screen.first().copied() else {
            return;
        };
        if let game::colliders::Shape::Circle { offset, .. } = collider.shape {
            let middle = view.screen_of(placed.then(&Transform::at(offset)).position);
            painter.line_segment([middle, first], egui::Stroke::new(1.0, ink));
        }
        on_screen.push(first);
        painter.add(egui::Shape::line(on_screen, egui::Stroke::new(1.25, ink)));
        self.layer_label(painter, first, collider.layers, ink);
    }

    /// The game's picture, made again when its size changes, and its
    /// sampling changed when the scaling does.
    pub(super) fn prepare(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        size: [u32; 2],
        filter: wgpu::FilterMode,
    ) {
        let same = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.target.size() == size && shown.filter == filter);
        if same {
            return;
        }
        let old = self.shown.take();
        let old_texture = old.as_ref().map(|o| o.texture);
        let target = match old {
            Some(Shown { target, .. }) if target.size() == size => target,
            _ => Target::new(&gpu.device, size),
        };
        let mut egui_renderer = gpu.renderer.write();
        let texture = match old_texture {
            Some(texture) => {
                egui_renderer.update_egui_texture_from_wgpu_texture(
                    &gpu.device,
                    target.view(),
                    filter,
                    texture,
                );
                texture
            }
            None => egui_renderer.register_native_texture(&gpu.device, target.view(), filter),
        };
        let quick = GamePicture::new(gpu, &mut egui_renderer, target.view());
        self.shown = Some(Shown {
            quick,
            target,
            texture,
            filter,
        });
    }
}

/// How much closer than the game a moment's page shows the level.
const CLOSER: f32 = 2.0;

/// How many straight pieces a zone's circle is drawn with.
const CIRCLE_STEPS: usize = 48;

/// How many points of smooth scrolling (a touchpad's) make one notch of a
/// mouse wheel, which is one zoom step.
const POINTS_PER_NOTCH: f32 = 50.0;

/// The wheel's notches this frame, up positive, parts of a notch kept.
pub(super) fn wheel_notches(ui: &egui::Ui) -> f32 {
    ui.input(|i| {
        i.events
            .iter()
            .map(|event| match event {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Point => delta.y / POINTS_PER_NOTCH,
                    egui::MouseWheelUnit::Page => delta.y * 3.0,
                },
                _ => 0.0,
            })
            .sum()
    })
}

/// How many times finer than the game's pixels the view is drawn: once at
/// zoom 1 and closer, so it looks exactly as the game does; zoomed out, as
/// many times as the screen shows each game pixel (`fit_scale`, whole), so
/// a picture shrinks with its shape kept instead of losing pixels. Never
/// more than 8 times, to bound the picture's size.
pub(super) fn detail(zoom: f32, fit_scale: f32, game: bool) -> u32 {
    // The game zoomed in by a part of a time: finer too, or its pixels
    // would come out at uneven sizes.
    let uneven = game && zoom.fract() != 0.0;
    if (zoom >= 1.0 && !uneven) || zoom.is_nan() || !fit_scale.is_finite() {
        return 1;
    }
    (fit_scale.floor() as u32).clamp(1, 8)
}

/// How many times finer than the game's pixels a picture shown at `fit` is
/// drawn, to be shrunk to it: enough that its pixels stay sharp, and no
/// bigger than a screen.
fn fine_enough(fit: &render::ShapeFit) -> u32 {
    const MOST_SIDE: u32 = 4096;
    let scale = fit.scale[0].max(fit.scale[1]);
    let room = MOST_SIDE / fit.resolution[0].max(fit.resolution[1]).max(1);
    (scale.ceil().clamp(1.0, 64.0) as u32).min(room.max(1))
}

/// Lays `colour` over `picture`, as solid as it is.
pub(super) fn lay_over(ui: &egui::Ui, picture: egui::Rect, colour: Option<[f32; 4]>) {
    if let Some([r, g, b, a]) = colour
        && a > 0.0
    {
        let [r, g, b, a] = [r, g, b, a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let ink = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
        ui.painter().rect_filled(picture, 0.0, ink);
    }
}

/// Draws each marker: the entity's three spokes, with a dark edge so it
/// shows on any picture.
fn draw_markers(ui: &egui::Ui, markers: &[(EntityId, Quad, egui::Pos2)]) {
    let painter = ui.painter();
    for (_, _, at) in markers {
        let spot = egui::Rect::from_center_size(*at, egui::vec2(size::MARKER, size::MARKER));
        for nudge in [
            egui::vec2(-1.0, 0.0),
            egui::vec2(1.0, 0.0),
            egui::vec2(0.0, -1.0),
            egui::vec2(0.0, 1.0),
        ] {
            icons::icon(painter, spot.translate(nudge), Icon::Empty, colour::APP);
        }
        icons::icon(painter, spot, Icon::Empty, colour::TEXT_PRIMARY);
    }
}

#[cfg(test)]
#[path = "viewport_tests.rs"]
mod tests;

/// Game code's line traces from its last few ticks, over the view (Show ›
/// Line traces), fading with age: one that hit red up to where it hit,
/// with a dot there and a short line the way the surface faces; one that
/// hit nothing green to its end.
fn trace_lines(
    painter: &egui::Painter,
    view: &View,
    traces: &[(u64, game::bridge::TraceSeen)],
    now: u64,
) {
    let width = 1.5;
    for (made, trace) in traces {
        let age = now.saturating_sub(*made) as f32 / super::play::TRACES_KEPT as f32;
        let fade = (1.0 - age).clamp(0.2, 1.0);
        let colour = |c: egui::Color32| c.gamma_multiply(fade);
        let from = view.screen_of(trace.from);
        match trace.hit {
            Some((point, normal)) => {
                let at = view.screen_of(point);
                painter.line_segment([from, at], egui::Stroke::new(width, colour(colour::ERROR)));
                painter.circle_filled(at, 3.0, colour(colour::ERROR));
                let facing = egui::vec2(normal[0], -normal[1]) * 10.0;
                painter.line_segment(
                    [at, at + facing],
                    egui::Stroke::new(width, colour(colour::WARNING)),
                );
            }
            None => {
                let to = view.screen_of(trace.to);
                painter.line_segment(
                    [from, to],
                    egui::Stroke::new(width, colour(colour::SUCCESS)),
                );
            }
        }
    }
}

/// A collider's or zone's `layers` (one bit each, layer 1 the lowest) in
/// words: each by its name where the project gives it one (`names`, layer 1
/// first), or its number.
pub(super) fn layer_words(layers: u16, names: &[String]) -> String {
    let words: Vec<String> = (0..game::colliders::LAYERS as usize)
        .filter(|n| layers & (1 << n) != 0)
        .map(|n| match names.get(n).map(|name| name.trim()) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => (n + 1).to_string(),
        })
        .collect();
    if words.is_empty() {
        "No layers".to_string()
    } else {
        format!("Layers: {}", words.join(", "))
    }
}
