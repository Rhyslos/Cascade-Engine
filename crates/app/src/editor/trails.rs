//! Trails while the game plays: where each entity with a Trail has been
//! lately, noted as each picture is drawn, and the sprites that show it:
//! fading copies of the entity, or a ribbon between two points on it. An
//! entity's trail is on when its own switch is, or on the frames its
//! animation (or its parent's, a sword in a hand) has ticked for it.

use game::kinds::Kind as Has;
use game::trails::Kind;
use game::world::{EntityId, World};
use render::{PictureId, Ribbon, Sprite};
use std::collections::{BTreeMap, HashMap};

/// A jump further than this between two pictures, in units, is a move to
/// another place, not a fast one: the ribbon starts again there.
const JUMP: f32 = 6.0;
/// The most places remembered for one ribbon.
const MOST_PLACES: usize = 240;
/// How many pieces a ribbon's bend between two places is cut into.
const PIECES: usize = 4;
/// Copies closer together than this, in units, aren't made: it stands still.
const STILL: f32 = 0.05;

/// The trails of the entities in the level.
#[derive(Debug, Default)]
pub(crate) struct Trails {
    /// In order, so trails over each other never change places.
    left: BTreeMap<EntityId, Left>,
    /// The game's time when they were last noted.
    noted: f64,
}

/// What one entity has left behind it, the oldest first.
#[derive(Debug, Default)]
struct Left {
    /// Whether it was on when last noted.
    on: bool,
    ribbon: Vec<Place>,
    copies: Vec<Copy>,
}

/// Where a ribbon's two ends were.
#[derive(Debug, Clone, Copy)]
struct Place {
    time: f64,
    ends: [[f32; 2]; 2],
    /// Whether it goes on from the place before.
    joined: bool,
}

/// How an entity looked.
#[derive(Debug, Clone)]
struct Copy {
    time: f64,
    at: [f32; 2],
    sprites: Vec<Sprite>,
}

impl Trails {
    /// Lets them all go: the game stopped, or went to another level.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Notes where each entity of `world` with a trail is at the game's
    /// `time`, and how it looks in `shown`. `by_frame` says whether an
    /// entity's animation is on a frame that turns trails on.
    pub(crate) fn note(
        &mut self,
        world: &World,
        time: f64,
        shown: &[(EntityId, Sprite)],
        by_frame: impl Fn(EntityId) -> bool,
    ) {
        let having = world.having(Has::Trail);
        if having.is_empty() {
            self.left.clear();
            return;
        }
        if time < self.noted {
            self.left.clear();
        }
        // Paused, or the same moment drawn again.
        if time == self.noted {
            return;
        }
        self.noted = time;
        self.left.retain(|id, _| having.contains(id));
        let mut copied: HashMap<EntityId, Vec<Sprite>> = HashMap::new();
        for id in having {
            let (Some(trail), Some(placed)) = (
                world.get(id).and_then(|e| e.trail.as_deref()),
                world.world_transform(id),
            ) else {
                continue;
            };
            let on = !world.hidden(id) && (trail.on || lit_by_frame(world, id, &by_frame));
            let left = self.left.entry(id).or_default();
            let gone = time - f64::from(trail.lasts);
            left.ribbon.retain(|p| p.time > gone);
            left.copies.retain(|c| c.time > gone);
            match trail.kind {
                Kind::Ribbon { ends } if on => {
                    let ends = ends.map(|e| placed.then(&game::world::Transform::at(e)).position);
                    let near =
                        |last: &Place| (0..2).all(|n| distance(last.ends[n], ends[n]) <= JUMP);
                    let joined = left.on && left.ribbon.last().is_some_and(near);
                    if left.ribbon.len() >= MOST_PLACES {
                        left.ribbon.remove(0);
                    }
                    left.ribbon.push(Place { time, ends, joined });
                }
                Kind::Copies { count, .. } if on => {
                    let every = f64::from(trail.lasts) / f64::from(count.max(1));
                    let due = left.copies.last().is_none_or(|last| {
                        time - last.time >= every && distance(last.at, placed.position) > STILL
                    });
                    if due {
                        copied.insert(id, Vec::new());
                    }
                }
                _ => {}
            }
            left.on = on;
        }
        if copied.is_empty() {
            return;
        }
        // Each sprite is in the copy of its own entity and of those above it.
        for (id, sprite) in shown {
            let mut at = Some(*id);
            while let Some(whose) = at {
                if let Some(sprites) = copied.get_mut(&whose) {
                    sprites.push(*sprite);
                }
                at = world.get(whose).and_then(|e| e.parent());
            }
        }
        for (id, sprites) in copied {
            let at = world.world_transform(id).map(|t| t.position);
            if let (Some(left), Some(at)) = (self.left.get_mut(&id), at) {
                left.copies.push(Copy { time, at, sprites });
            }
        }
    }

    /// The sprites showing them all, each just behind its entity. `square` is
    /// one white pixel.
    pub(crate) fn sprites(&self, world: &World, square: PictureId) -> Vec<Sprite> {
        let mut sprites = Vec::new();
        for (id, left) in &self.left {
            let (Some(trail), Some(place)) = (
                world.get(*id).and_then(|e| e.trail.as_deref()),
                world.draw_place(*id),
            ) else {
                continue;
            };
            let mut drawn = crate::level_sprites::drawn_at(world, &place, None);
            drawn.depth -= 0.0005;
            // How solid it still is, left at `time`: 1 now, 0 once it's gone.
            let solid = |time: f64| {
                let gone = (self.noted - time) as f32 / trail.lasts.max(f32::EPSILON);
                (1.0 - gone).clamp(0.0, 1.0)
            };
            let [r, g, b, a] = trail.colour;
            if let Kind::Copies { plain, .. } = trail.kind {
                for copy in &left.copies {
                    let far = solid(copy.time);
                    sprites.extend(copy.sprites.iter().map(|sprite| {
                        let mut sprite = drawn.on(*sprite);
                        sprite.tint[3] *= a * far;
                        if plain && !sprite.shard {
                            sprite.flash = [r, g, b, 1.0];
                        }
                        sprite.adds = trail.adds;
                        sprite
                    }));
                }
            }
            for (from, to) in pieces(&left.ribbon) {
                sprites.push(drawn.on(Sprite {
                    tint: [r, g, b, a],
                    adds: trail.adds,
                    ..Sprite::ribbon(
                        square,
                        from.0[0],
                        Ribbon {
                            to: [from.0[1], to.0[0], to.0[1]],
                            solid: [solid(from.1), solid(to.1)],
                        },
                    )
                }));
            }
        }
        sprites
    }
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether `id`'s animation, or that of anything it's on, turns trails on
/// with the frame it shows.
fn lit_by_frame(world: &World, id: EntityId, by_frame: &impl Fn(EntityId) -> bool) -> bool {
    let mut at = Some(id);
    while let Some(whose) = at {
        if by_frame(whose) {
            return true;
        }
        at = world.get(whose).and_then(|e| e.parent());
    }
    false
}

/// Where a ribbon's ends were, and when.
type Edge = ([[f32; 2]; 2], f64);

/// The ribbon through `places` in short straight pieces, bending smoothly
/// through each place.
fn pieces(places: &[Place]) -> Vec<(Edge, Edge)> {
    let mut cut = Vec::new();
    for n in 1..places.len() {
        let (from, to) = (places[n - 1], places[n]);
        if !to.joined {
            continue;
        }
        let before = if from.joined && n >= 2 {
            places[n - 2]
        } else {
            from
        };
        let after = places
            .get(n + 1)
            .filter(|p| p.joined)
            .copied()
            .unwrap_or(to);
        let at = |t: f32| -> Edge {
            let ends = [0, 1].map(|e| {
                [0, 1].map(|x| {
                    let [a, b, c, d] = [before, from, to, after].map(|p| p.ends[e][x]);
                    // Catmull and Rom's curve through b and c.
                    0.5 * (2.0 * b
                        + (c - a) * t
                        + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                        + (3.0 * b - a - 3.0 * c + d) * t * t * t)
                })
            });
            (ends, from.time + (to.time - from.time) * f64::from(t))
        };
        for piece in 0..PIECES {
            let [a, b] = [piece, piece + 1].map(|p| at(p as f32 / PIECES as f32));
            if a.0 != b.0 {
                cut.push((a, b));
            }
        }
    }
    cut
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::trails::Trail;
    use game::world::Transform;

    /// Notes a runner's trail over 30 pictures, 10 units a second to the
    /// right, `each` changing the world before every one.
    fn run(trail: Trail, mut each: impl FnMut(&mut World, EntityId, usize)) -> (Trails, World) {
        let mut world = World::default();
        let id = world.spawn("Runner", Transform::default());
        world.get_mut(id).unwrap().trail = Some(Box::new(Trail { on: true, ..trail }));
        let mut trails = Trails::default();
        for n in 1..=30 {
            let time = n as f64 / 60.0;
            world.place_mut(id).unwrap().position = [time as f32 * 10.0, 0.0];
            each(&mut world, id, n);
            let at = world.world_transform(id).unwrap().position;
            let shown = [(id, Sprite::new(PictureId::nth(3), at))];
            trails.note(&world, time, &shown, |_| false);
        }
        (trails, world)
    }

    #[test]
    fn a_dash_leaves_fading_copies_of_how_it_looked_where_it_was() {
        let (trails, world) = run(Trail::copies(), |_, _, _| ());
        let copies = trails.sprites(&world, PictureId::nth(0));
        assert!((3..=5).contains(&copies.len()), "{}", copies.len());
        assert!(copies.iter().all(|s| s.picture == PictureId::nth(3)));
        let ahead =
            |w: &[Sprite]| w[0].position[0] < w[1].position[0] && w[0].tint[3] < w[1].tint[3];
        assert!(copies.windows(2).all(ahead), "the older, the fainter");
        assert!(copies.iter().all(|s| s.flash[3] == 1.0), "in one colour");
        // Standing still it leaves none, and off, what's there runs out.
        let still = |world: &mut World, id, _| world.place_mut(id).unwrap().position = [0.0, 0.0];
        let (trails, world) = run(Trail::copies(), still);
        assert!(trails.sprites(&world, PictureId::nth(0)).len() <= 1);
        let (trails, world) = run(Trail::copies(), |world, id, n| {
            world.get_mut(id).unwrap().trail.as_mut().unwrap().on = n < 10;
        });
        assert!(trails.sprites(&world, PictureId::nth(0)).is_empty());
    }

    #[test]
    fn a_ribbon_joins_where_its_ends_were_and_breaks_when_off_or_moved_away() {
        let arrow = || Trail::ribbon([[0.0, 0.0], [0.0, 1.0]]);
        let (trails, world) = run(arrow(), |_, _, _| ());
        let whole = trails.sprites(&world, PictureId::nth(0));
        assert!(whole.len() >= 8 * PIECES, "{}", whole.len());
        let ribbon = |s: &Sprite| s.as_ribbon().unwrap();
        let last = ribbon(whole.last().unwrap());
        assert!((last.to[2][0] - 5.0).abs() < 1e-4, "up to where it is now");
        assert_eq!(last.solid[1], 1.0);
        let mut dark = whole.clone();
        crate::level_sprites::light(&mut dark, [0.2; 3]);
        assert_eq!(ribbon(dark.last().unwrap()), last, "dark where it was");
        assert!(dark[0].tint[0] < whole[0].tint[0]);
        assert!(
            whole
                .iter()
                .all(|s| ribbon(s).solid[0] < ribbon(s).solid[1])
        );
        // Off for a picture, or put down far away: a gap, never a streak.
        let widest = |trails: &Trails, world: &World| {
            let far = |s: &Sprite| ribbon(s).to[1][0] - s.position[0];
            trails
                .sprites(world, PictureId::nth(0))
                .iter()
                .map(far)
                .fold(0.0, f32::max)
        };
        let (trails, world) = run(arrow(), |world, id, n| {
            world.get_mut(id).unwrap().trail.as_mut().unwrap().on = n != 26;
        });
        assert!(widest(&trails, &world) < 0.1);
        let (trails, world) = run(arrow(), |world, id, n| {
            if n >= 27 {
                world.place_mut(id).unwrap().position = [500.0 + n as f32 / 6.0, 0.0];
            }
        });
        assert!(widest(&trails, &world) < 0.1);
    }

    #[test]
    fn a_frame_of_the_one_holding_it_turns_a_sword_s_trail_on() {
        let mut world = World::default();
        let hero = world.spawn("Hero", Transform::default());
        let sword = world.spawn_child(hero, "Sword", Transform::default());
        world.get_mut(sword).unwrap().trail =
            Some(Box::new(Trail::ribbon([[0.0, 0.0], [0.0, 1.0]])));
        let mut trails = Trails::default();
        for n in 1..=5 {
            world.place_mut(hero).unwrap().position = [n as f32 * 0.2, 0.0];
            trails.note(&world, f64::from(n) / 60.0, &[], |id| id == hero && n > 2);
        }
        assert_eq!(trails.left[&sword].ribbon.len(), 3);
        // A picture drawn again at the same moment notes nothing more.
        trails.note(&world, 5.0 / 60.0, &[], |_| true);
        assert_eq!(trails.left[&sword].ribbon.len(), 3);
    }
}
