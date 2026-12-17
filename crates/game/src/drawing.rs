//! Draw order: what's drawn in front of what.
//!
//! The project has draw layers, back to front ([`Drawing`]): a higher layer
//! is always in front of a lower one, whatever stands where. Each layer
//! either sorts what's on it by where it stands (`by_feet`, whoever stands
//! lower on screen in front, so a character walks behind a tree and in
//! front of it again) or keeps it in order alone.
//!
//! An entity can say how it's drawn ([`Draw`]): its layer, its order in
//! the layer (a higher order is in front, before where it stands counts),
//! and its sort point, how far above its feet the line is that it's sorted
//! by (a house sorts by its front wall, not the bottom of its picture). An
//! entity that doesn't say is drawn with its parent, just in front of it;
//! one with no parent that doesn't say is on the default layer.
//!
//! [`World::draw_place`] works out where an entity is drawn.

use crate::world::{EntityId, World};

/// How an entity says it's drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    /// Its draw layer, by name; the default layer's for none (or its
    /// parent's, for a child). A layer the project hasn't is the default
    /// one, and Problems says so.
    pub layer: Option<String>,
    /// Its order in the layer: a higher one is in front of a lower one,
    /// before where they stand counts.
    pub order: i32,
    /// How far above its feet, in units, the line is that it's sorted by,
    /// on a layer that sorts by feet.
    pub sort_point: f32,
}

impl Default for Draw {
    fn default() -> Self {
        Self {
            layer: None,
            order: 0,
            sort_point: 0.0,
        }
    }
}

impl Draw {
    /// Whether it says nothing a missing one wouldn't.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// The lowest and highest order an entity may have.
pub const ORDERS: std::ops::RangeInclusive<i32> = -9_999..=9_999;

/// The furthest a sort point may be from its feet, each way, in units.
pub const MOST_SORT_POINT: f32 = 1_000.0;

/// The most draw layers a project has.
pub const MOST_LAYERS: usize = 32;

/// One draw layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawLayer {
    /// Its name, which game code knows it by (`DrawLayer.Ground`).
    pub name: String,
    /// Whether what's on it is sorted by where it stands (lower on screen
    /// in front); otherwise by its order alone, then its place in the level.
    pub by_feet: bool,
}

impl DrawLayer {
    /// A layer called `name`.
    pub fn new(name: &str, by_feet: bool) -> Self {
        Self {
            name: name.to_string(),
            by_feet,
        }
    }
}

/// The project's draw layers, back to front, and which one an entity that
/// doesn't say is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    /// Back to front, at least one.
    pub layers: Vec<DrawLayer>,
    /// The default layer's place in `layers`.
    pub default: usize,
}

/// The default layer's name in a new project.
pub const DEFAULT_LAYER: &str = "Default";

impl Default for Drawing {
    /// Background (floors and backdrops, in order), Default (sorted by
    /// feet) and Foreground (roofs and treetops, in order).
    fn default() -> Self {
        Self {
            layers: vec![
                DrawLayer::new("Background", false),
                DrawLayer::new(DEFAULT_LAYER, true),
                DrawLayer::new("Foreground", false),
            ],
            default: 1,
        }
    }
}

impl Drawing {
    /// The layer called `name`'s place, if there is one.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.layers.iter().position(|l| l.name == name)
    }

    /// The default layer's name.
    pub fn default_name(&self) -> &str {
        self.layers
            .get(self.default)
            .map_or(DEFAULT_LAYER, |l| l.name.as_str())
    }

    /// Kept sound: at least one layer, at most [`MOST_LAYERS`], the default
    /// one among them.
    pub fn kept_sound(mut self) -> Self {
        if self.layers.is_empty() {
            return Self::default();
        }
        self.layers.truncate(MOST_LAYERS);
        self.default = self.default.min(self.layers.len() - 1);
        self
    }
}

/// Where an entity is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawPlace {
    /// Its layer's place, back to front.
    pub layer: usize,
    /// Whether it said its layer (itself or a parent): one that didn't
    /// keeps where its kind has always been (a tile map behind the rest of
    /// its layer, a parallax layer behind or in front of everything).
    pub chosen: bool,
    /// Its order in the layer.
    pub order: i32,
    /// Whether its layer sorts by feet.
    pub by_feet: bool,
    /// The entity its family sorts with: the nearest of it and its parents
    /// that says how it's drawn, or its family's top.
    pub head: EntityId,
    /// How many parents it has below its head.
    pub below_head: usize,
    /// Its head's sort point.
    pub sort_point: f32,
}

impl World {
    /// The project's draw layers, as the game was given them.
    pub fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    /// Sets the project's draw layers.
    pub fn set_drawing(&mut self, drawing: Drawing) {
        self.drawing = drawing.kept_sound();
    }

    /// Where `id` is drawn: as it says, or as its nearest parent that says,
    /// or on the default layer; none if it isn't there.
    pub fn draw_place(&self, id: EntityId) -> Option<DrawPlace> {
        let mut at = id;
        let mut below_head = 0;
        let mut top = id;
        let mut said = None;
        for _ in 0..=self.len() {
            let entity = self.get(at)?;
            if let Some(draw) = entity.draw.as_deref() {
                said = Some((at, draw));
                break;
            }
            top = at;
            match entity.parent() {
                Some(parent) => {
                    at = parent;
                    below_head += 1;
                }
                None => break,
            }
        }
        let drawing = &self.drawing;
        let (head, layer, chosen, order, sort_point) = match said {
            Some((head, draw)) => {
                let layer = draw.layer.as_deref().and_then(|n| drawing.find(n));
                (
                    head,
                    layer.unwrap_or(drawing.default),
                    draw.layer.is_some(),
                    draw.order,
                    draw.sort_point,
                )
            }
            None => (top, drawing.default, false, 0, 0.0),
        };
        let by_feet = drawing.layers.get(layer).is_none_or(|l| l.by_feet);
        Some(DrawPlace {
            layer,
            chosen,
            order,
            by_feet,
            head,
            below_head,
            sort_point,
        })
    }

    /// The draw layers the level's entities name that the project hasn't,
    /// each with the first entity naming it.
    pub fn unknown_draw_layers(&self) -> Vec<(String, EntityId)> {
        let mut found: Vec<(String, EntityId)> = Vec::new();
        for (id, entity) in self.iter() {
            if let Some(name) = entity.draw.as_deref().and_then(|d| d.layer.as_deref())
                && self.drawing.find(name).is_none()
                && !found.iter().any(|(n, _)| n == name)
            {
                found.push((name.to_string(), id));
            }
        }
        found
    }

    /// The highest and lowest order said on the layer `layer` by any entity
    /// but `besides`, if any says one.
    pub fn orders_on(&self, layer: usize, besides: EntityId) -> Option<(i32, i32)> {
        let mut seen: Option<(i32, i32)> = None;
        for (id, entity) in self.iter() {
            if id == besides || entity.draw.is_none() {
                continue;
            }
            let Some(place) = self.draw_place(id) else {
                continue;
            };
            if place.layer != layer || place.head != id {
                continue;
            }
            seen = Some(match seen {
                None => (place.order, place.order),
                Some((low, high)) => (low.min(place.order), high.max(place.order)),
            });
        }
        seen
    }
}

/// Renames the draw layer `was` to `now` on every entity of `world` that
/// names it, or takes it off them (`now` none): whether any changed.
pub fn rename_layer(world: &mut World, was: &str, now: Option<&str>) -> bool {
    let named: Vec<EntityId> = world
        .iter()
        .filter(|(_, e)| e.draw.as_deref().and_then(|d| d.layer.as_deref()) == Some(was))
        .map(|(id, _)| id)
        .collect();
    for id in &named {
        if let Some(entity) = world.state_mut(*id)
            && let Some(draw) = entity.draw.as_deref_mut()
        {
            draw.layer = now.map(str::to_string);
            if draw.is_plain() {
                entity.draw = None;
            }
        }
    }
    !named.is_empty()
}
