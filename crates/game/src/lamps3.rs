//! Lights in a 3D level besides its sun: a lamp that shines all round, or a cone
//! of light. What's in the way throws a shadow.

use crate::in3d::V3;
use crate::kinds::Kind;
use crate::world::{EntityId, World};
use serde::{Deserialize, Serialize};

/// The farthest a light may reach, in metres.
pub const FURTHEST3: f32 = 200.0;
/// The brightest one is.
pub const BRIGHTEST: f32 = 1_000.0;
/// The narrowest and the widest cone, in degrees all across.
pub const CONES: [f32; 2] = [2.0, 160.0];

/// An entity's light.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Light3 {
    /// How bright it is a metre away: 1 as made.
    #[serde(with = "crate::short")]
    pub bright: f32,
    /// How far it reaches, in metres.
    #[serde(with = "crate::short")]
    pub reach: f32,
    /// Its colour.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// How wide its cone is, in degrees all across, forward from it: none for all
    /// round.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub cone: Option<f32>,
    /// How much of its cone is a soft edge, from 0 to 1.
    #[serde(with = "crate::short")]
    pub soft: f32,
    /// It wavers a little, like a flame.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flickers: bool,
    /// It goes through everything: nothing throws a shadow in it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_shadow: bool,
    /// It's out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

impl Default for Light3 {
    /// A lantern's.
    fn default() -> Self {
        Self {
            bright: 1.0,
            reach: 8.0,
            colour: [1.0, 0.78, 0.45],
            cone: None,
            soft: 0.4,
            flickers: false,
            no_shadow: false,
            off: false,
        }
    }
}

/// Why `light` can't be used as it is, if it can't.
pub fn light3_problem(light: &Light3) -> Option<String> {
    if !(0.0..=BRIGHTEST).contains(&light.bright) {
        return Some(format!("a light is from 0 to {BRIGHTEST} bright"));
    }
    if !(0.0..=FURTHEST3).contains(&light.reach) {
        return Some(format!("a light reaches from 0 to {FURTHEST3} metres"));
    }
    let shares = [
        light.colour[0],
        light.colour[1],
        light.colour[2],
        light.soft,
    ];
    if !shares.iter().all(|v| (0.0..=1.0).contains(v)) {
        return Some("a light's colour and its soft edge are numbers from 0 to 1".into());
    }
    let [narrow, wide] = CONES;
    if light
        .cone
        .is_some_and(|cone| !(narrow..=wide).contains(&cone))
    {
        return Some(format!(
            "a light's cone is from {narrow} to {wide} degrees wide"
        ));
    }
    None
}

/// A light that's lit, as it is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lit3 {
    /// Whose it is.
    pub id: EntityId,
    /// It, as bright and reaching as far as it does now.
    pub light: Light3,
    /// The way it shines, for a cone.
    pub way: V3,
}

impl World {
    /// The 3D lights that are lit at `time`, in seconds.
    pub fn lit3(&self, time: f64) -> Vec<Lit3> {
        let all = self.having(Kind::Light3).into_iter();
        all.filter(|id| !self.hidden(*id))
            .filter_map(|id| {
                let mut light = self.in3d(id)?.light.filter(|light| !light.off)?;
                let place = self.place3(id)?;
                light.reach *= place.size;
                if light.flickers {
                    let (bright, reach) = crate::lights::flicker(time, id.slot() as u32);
                    light.bright *= bright;
                    light.reach *= reach;
                }
                Some(Lit3 {
                    id,
                    light,
                    way: place.turn.0[2],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in3d::In3d;
    use crate::world::Transform;

    fn lamp(light: Light3) -> (World, EntityId) {
        let mut world = World::default();
        let id = world.spawn("Lamp", Transform::default());
        world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
            light: Some(light),
            turn: [90.0, 0.0, 0.0],
            size: 2.0,
            ..In3d::at([1.0, 2.0, 3.0])
        }));
        (world, id)
    }

    #[test]
    fn a_light_shines_the_way_its_turned_as_big_as_it_is_and_not_when_its_out() {
        let (mut world, id) = lamp(Light3::default());
        let lit = world.lit3(0.0);
        assert_eq!((lit.len(), lit[0].id, lit[0].light.reach), (1, id, 16.0));
        assert!(
            (lit[0].way[1] + 1.0).abs() < 1.0e-5,
            "down: {:?}",
            lit[0].way
        );
        world.get_mut(id).unwrap().hidden = true;
        assert!(world.lit3(0.0).is_empty());
        let (world, _) = lamp(Light3 {
            off: true,
            ..Light3::default()
        });
        assert!(world.lit3(0.0).is_empty());
    }

    #[test]
    fn a_flame_wavers_and_the_rest_dont() {
        let (world, _) = lamp(Light3 {
            flickers: true,
            ..Light3::default()
        });
        let bright: Vec<f32> = (0..20)
            .map(|n| world.lit3(f64::from(n) * 0.05)[0].light.bright)
            .collect();
        assert!(bright.iter().any(|b| (b - bright[0]).abs() > 0.02));
        assert!(
            bright.iter().all(|b| (0.8..=1.01).contains(b)),
            "{bright:?}"
        );
        let (world, _) = lamp(Light3::default());
        assert_eq!(world.lit3(0.0), world.lit3(1.7));
    }

    #[test]
    fn whats_kept_reads_back_and_what_cant_be_is_said() {
        let light = Light3 {
            cone: Some(45.0),
            flickers: true,
            ..Light3::default()
        };
        let text = toml::to_string(&light).unwrap();
        assert_eq!(toml::from_str::<Light3>(&text).unwrap(), light, "{text}");
        let wrong = |light: Light3| light3_problem(&light).is_some();
        assert!(light3_problem(&light).is_none());
        assert!(wrong(Light3 {
            cone: Some(170.0),
            ..light
        }));
        assert!(wrong(Light3 {
            reach: f32::NAN,
            ..light
        }));
        assert!(wrong(Light3 {
            bright: -1.0,
            ..light
        }));
        assert!(wrong(Light3 { soft: 2.0, ..light }));
    }
}
