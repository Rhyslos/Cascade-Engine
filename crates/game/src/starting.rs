//! Starting a level: what it's given as the game begins in it, by Play, by
//! game code going to another level, or by loading a saved game.

use crate::code::Component;
use crate::drawing::Drawing;
use crate::world::{EntityId, World};

/// The project's settings a level is played with.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// The steepest slope a walker can walk, in degrees.
    pub steepest_slope: f32,
    /// How gravity pulls bodies, in units a second each second, across and
    /// up.
    pub gravity: [f32; 2],
    /// Whether things move by full movement, at home among bodies.
    pub full_movement: bool,
    /// The project's materials.
    pub materials: crate::materials::Materials,
    /// The draw layers.
    pub drawing: Drawing,
    /// The project's looks, for a 3D level's picture.
    pub looks: crate::look_files::Looks,
}

impl World {
    /// Starts the level at game time `now`: its own code and its tile
    /// maps' code put on entities, the project's settings, its clips from
    /// their first frames and where its camera is.
    pub fn start_level(&mut self, rules: &Rules, now: f64) {
        self.hold_level_code();
        self.put_tile_map_code();
        self.camera_start = self.camera_place();
        self.follow_rules(rules);
        let ids: Vec<EntityId> = self.iter().map(|(id, _)| id).collect();
        crate::clips::start_clips_now(self, ids, now);
    }

    fn follow_rules(&mut self, rules: &Rules) {
        self.set_steepest_slope(rules.steepest_slope);
        self.set_gravity(rules.gravity);
        self.set_full_movement(rules.full_movement);
        self.set_materials(rules.materials.clone());
        self.set_drawing(rules.drawing.clone());
        self.set_looks(&rules.looks);
    }

    /// Starts a level from a saved game, whose code is on its entities
    /// already: the project's settings, its clips carrying on from where
    /// they were at game time `now`, and where the camera was as the level
    /// first started.
    pub fn start_saved(&mut self, rules: &Rules, now: f64, camera: Option<[f32; 2]>) {
        let pull = self.gravity_by_code();
        self.follow_rules(rules);
        if let Some(pull) = pull {
            self.pull_by_code(pull);
        }
        self.camera_start = camera;
        self.goes_on = true;
        let ids: Vec<EntityId> = self.iter().map(|(id, _)| id).collect();
        crate::clips::carry_clips_on(self, ids, now);
    }

    /// Where the camera was as the level started, if it had one.
    pub fn camera_start(&self) -> Option<[f32; 2]> {
        self.camera_start
    }

    /// How far what's seen at `tick` has moved since the level started,
    /// for parallax layers; nowhere before it has.
    pub fn camera_moved(&self, tick: u64) -> [f32; 2] {
        match (self.camera_start, self.looking_at(tick)) {
            (Some(start), Some(now)) => [now[0] - start[0], now[1] - start[1]],
            _ => [0.0, 0.0],
        }
    }

    fn camera_place(&self) -> Option<[f32; 2]> {
        let camera = self.active_camera()?;
        Some(self.world_transform(camera)?.position)
    }

    /// Puts each tile map's code on the entity showing it, once each.
    pub fn put_tile_map_code(&mut self) {
        let ids: Vec<EntityId> = self.iter().map(|(id, _)| id).collect();
        for id in ids {
            let Some(entity) = self.get_mut(id) else {
                continue;
            };
            let Some(code) = entity.tiles.as_deref().map(|m| m.code.clone()) else {
                continue;
            };
            for module in code {
                if !entity.code.iter().any(|c| c.module == module) {
                    entity.code.push(Component::new(&module));
                }
            }
        }
    }
}
