//! Entity templates: ready-made saved entities to start from, picked in
//! the New entity window (`Template`). Each is made of the engine's own
//! components, and those that need a little code carry it as built-in
//! code, kept in the entity's own file: a template adds no other file to
//! the project. Its code is named after the file, as built-in code is, so
//! two entities made from one template never clash.

use crate::ui::icons::Icon;
use game::cameras::Camera;
use game::character::Character;
use game::code::Component;
use game::colliders::{Collider, NEW_BOX, Shape, Surface};
use game::paths::{Follows, Path};
use game::world::{EntityId, Look, NO_PICTURE, Transform, World};
use game::zones::{Zone, ZoneShape};

/// The tag players are found by, added to the project's list when a
/// template that looks for it is made.
pub(super) const PLAYER_TAG: &str = "Player";

/// A ready-made entity to start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Template {
    /// One empty entity.
    #[default]
    Empty,
    PlatformerPlayer,
    TopDownPlayer,
    WalkingEnemy,
    Coin,
    Trigger,
    MovingPlatform,
    Checkpoint,
    Crate,
    Ball,
    Barrel,
    Door,
    Seesaw,
    Bridge,
    Chain,
    Cart,
    Lift,
    SwingingAxe,
}

impl Template {
    /// In the window's order.
    pub(super) const ALL: [Self; 18] = [
        Self::Empty,
        Self::PlatformerPlayer,
        Self::TopDownPlayer,
        Self::WalkingEnemy,
        Self::Coin,
        Self::Trigger,
        Self::MovingPlatform,
        Self::Checkpoint,
        Self::Crate,
        Self::Ball,
        Self::Barrel,
        Self::Door,
        Self::Seesaw,
        Self::Bridge,
        Self::Chain,
        Self::Cart,
        Self::Lift,
        Self::SwingingAxe,
    ];

    /// Its name on its tile.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::PlatformerPlayer => "Platformer player",
            Self::TopDownPlayer => "Top-down player",
            Self::WalkingEnemy => "Walking enemy",
            Self::Coin => "Coin",
            Self::Trigger => "Trigger",
            Self::MovingPlatform => "Moving platform",
            Self::Checkpoint => "Checkpoint",
            Self::Crate => "Crate",
            Self::Ball => "Ball",
            Self::Barrel => "Barrel",
            Self::Door => "Door",
            Self::Seesaw => "Seesaw",
            Self::Bridge => "Bridge",
            Self::Chain => "Chain",
            Self::Cart => "Cart",
            Self::Lift => "Lift",
            Self::SwingingAxe => "Swinging axe",
        }
    }

    /// Its tile's picture.
    pub(super) fn icon(self) -> Icon {
        match self {
            Self::Empty => Icon::Empty,
            Self::PlatformerPlayer => Icon::Jump,
            Self::TopDownPlayer => Icon::Move,
            Self::WalkingEnemy => Icon::Enemy,
            Self::Coin => Icon::Coin,
            Self::Trigger => Icon::Trigger,
            Self::MovingPlatform => Icon::Platform,
            Self::Checkpoint => Icon::Flag,
            Self::Crate => Icon::Crate,
            Self::Ball => Icon::Ball,
            Self::Barrel => Icon::Barrel,
            Self::Door => Icon::Door,
            Self::Seesaw => Icon::Seesaw,
            Self::Bridge => Icon::Bridge,
            Self::Chain => Icon::Chain,
            Self::Cart => Icon::Cart,
            Self::Lift => Icon::Lift,
            Self::SwingingAxe => Icon::Axe,
        }
    }

    /// The name offered for the file made from it.
    pub(super) fn first_name(self) -> &'static str {
        match self {
            Self::Empty => "Entity",
            Self::PlatformerPlayer | Self::TopDownPlayer => "Player",
            Self::WalkingEnemy => "Enemy",
            Self::Coin => "Coin",
            Self::Trigger => "Trigger",
            Self::MovingPlatform => "Platform",
            Self::Checkpoint => "Checkpoint",
            Self::Crate => "Crate",
            Self::Ball => "Ball",
            Self::Barrel => "Barrel",
            Self::Door => "Door",
            Self::Seesaw => "Seesaw",
            Self::Bridge => "Bridge",
            Self::Chain => "Chain",
            Self::Cart => "Cart",
            Self::Lift => "Lift",
            Self::SwingingAxe => "Axe",
        }
    }

    /// What it does, in a sentence, said under the tiles while it's picked.
    pub(super) fn about(self) -> &'static str {
        match self {
            Self::Empty => "One empty entity, with only a name and a place.",
            Self::PlatformerPlayer => {
                "Runs and jumps with Move and Jump, with a camera following it."
            }
            Self::TopDownPlayer => "Walks every way with Move, stopping against walls.",
            Self::WalkingEnemy => {
                "Walks back and forth, turning at walls and at the edges of platforms."
            }
            Self::Coin => "Goes when the player touches it, adding what it's worth to its count.",
            Self::Trigger => {
                "A zone that hears what comes in and goes out, its code ready to fill in."
            }
            Self::MovingPlatform => {
                "Goes back and forth along its path, carrying what stands on it."
            }
            Self::Checkpoint => "Remembers where the player last walked through one.",
            Self::Crate => "Falls, stacks, slides and tips over.",
            Self::Ball => "Falls, rolls and bounces.",
            Self::Barrel => "Stands as a crate does, and rolls once it's tipped over.",
            Self::Door => "Swings on its hinge when it's walked into, and closes by itself.",
            Self::Seesaw => "A plank that tips to the side with more weight on it.",
            Self::Bridge => {
                "Planks joined end to end, held at both ends. It sags under what walks on it."
            }
            Self::Chain => "Links that hang from the first. Join something to the last.",
            Self::Cart => {
                "Rolls on two wheels that give over bumps. Its wheels' joints have a motor to turn on."
            }
            Self::Lift => "Goes up and down, waiting at each end, and carries what stands on it.",
            Self::SwingingAxe => {
                "Swings from side to side, and knocks what's in its way. Its Touched says what."
            }
        }
    }

    /// What it's made of, as chips under its sentence.
    pub(super) fn parts(self) -> &'static [&'static str] {
        match self {
            Self::Empty => &[],
            Self::PlatformerPlayer => &["Sprite", "Box collider", "Character", "Camera child"],
            Self::TopDownPlayer => &["Sprite", "Box collider", "Character from above"],
            Self::WalkingEnemy => &["Sprite", "Box collider", "Built-in code"],
            Self::Coin => &["Sprite", "Zone", "Built-in code"],
            Self::Trigger => &["Zone", "Built-in code"],
            Self::MovingPlatform => &["Path", "Sprite", "Box collider", "Follows a path"],
            Self::Checkpoint => &["Sprite", "Zone", "Built-in code"],
            Self::Crate => &["Sprite", "Box collider", "Body"],
            Self::Ball => &["Sprite", "Circle collider", "Body"],
            Self::Barrel => &["Sprite", "Freeform collider", "Body"],
            Self::Door => &["Sprite", "Box collider", "Body", "Pin joint"],
            Self::Seesaw => &["Sprite", "Box collider", "Body", "Pin joint"],
            Self::Bridge => &["8 planks", "9 pin joints"],
            Self::Chain => &["8 links", "8 pin joints"],
            Self::Cart => &["Sprite", "Box collider", "Body", "2 wheels"],
            Self::Lift => &[
                "Sprite",
                "Box collider",
                "Body",
                "Slider joint",
                "Built-in code",
            ],
            Self::SwingingAxe => &[
                "Sprite",
                "Freeform collider",
                "Body",
                "Pin joint",
                "Built-in code",
            ],
        }
    }

    /// The tag it's given, if any.
    pub(super) fn tag(self) -> Option<&'static str> {
        matches!(self, Self::PlatformerPlayer | Self::TopDownPlayer).then_some(PLAYER_TAG)
    }

    /// Whether its code asks for the Player tag, so the project needs it.
    pub(super) fn needs_player_tag(self) -> bool {
        self.tag().is_some() || matches!(self, Self::Coin | Self::Checkpoint)
    }

    /// The modules its built-in code makes when it's called `module`: the
    /// one on the entity first, then any code for the whole game beside it.
    pub(super) fn modules(self, module: &str) -> Vec<String> {
        match self {
            Self::Coin => vec![module.to_string(), format!("{module}Count")],
            Self::Checkpoint => vec![module.to_string(), format!("{module}Reached")],
            _ if self.code(module).is_some() => vec![module.to_string()],
            _ => Vec::new(),
        }
    }

    /// Its built-in code, its module called `module`, if it has any.
    pub(super) fn code(self, module: &str) -> Option<String> {
        let text = match self {
            Self::Empty
            | Self::PlatformerPlayer
            | Self::TopDownPlayer
            | Self::MovingPlatform
            | Self::Crate
            | Self::Ball
            | Self::Barrel
            | Self::Door
            | Self::Seesaw
            | Self::Bridge
            | Self::Chain
            | Self::Cart => return None,
            Self::WalkingEnemy => WALKER,
            Self::Coin => COIN,
            Self::Trigger => TRIGGER,
            Self::Checkpoint => CHECKPOINT,
            Self::Lift => super::templates_joined::LIFT,
            Self::SwingingAxe => super::templates_joined::AXE,
        };
        Some(text.replace("{M}", module))
    }

    /// The collider of one that falls and is knocked about, turning with it.
    fn loose_collider(self) -> Option<Collider> {
        let (shape, bounce) = match self {
            Self::Crate => (NEW_BOX, 0.0),
            Self::Ball => {
                let round = Shape::Circle {
                    radius: 0.5,
                    offset: [0.0, 0.5],
                };
                (round, 0.5)
            }
            Self::Barrel => {
                // Wider at its middle than at its ends.
                let points = [
                    [-0.3, 0.0],
                    [0.3, 0.0],
                    [0.38, 0.3],
                    [0.4, 0.6],
                    [0.38, 0.9],
                    [0.3, 1.2],
                    [-0.3, 1.2],
                    [-0.38, 0.9],
                    [-0.4, 0.6],
                    [-0.38, 0.3],
                ];
                let points = points.to_vec();
                (
                    Shape::Outline {
                        points,
                        holes: Vec::new(),
                    },
                    0.0,
                )
            }
            _ => return None,
        };
        let surface = Surface {
            bounce,
            ..Surface::default()
        };
        Some(Collider {
            turns: true,
            surface: (bounce > 0.0).then(|| Box::new(surface)),
            ..Collider::solid(shape)
        })
    }

    /// Its entities, the top one called `name`, its built-in code's
    /// module (`module`) put on it if it has code.
    pub(super) fn world(self, name: &str, module: &str) -> World {
        let mut world = World::default();
        let top = world.spawn(name, Transform::default());
        let code = self.code(module).is_some();
        let made_here = |entity: &mut game::world::Entity| {
            if let Some(tag) = self.tag() {
                entity.tags.push(tag.to_string());
            }
            if code {
                entity.code.push(Component::new(module));
            }
            let sprite = Some(Look::new(NO_PICTURE));
            match self {
                Self::Empty
                | Self::MovingPlatform
                | Self::Door
                | Self::Seesaw
                | Self::Bridge
                | Self::Chain
                | Self::Cart
                | Self::Lift
                | Self::SwingingAxe => {}
                Self::PlatformerPlayer => {
                    entity.look = sprite;
                    entity.collider = Some(Collider::solid(NEW_BOX));
                    entity.character = Some(Box::new(Character::default()));
                }
                Self::TopDownPlayer => {
                    entity.look = sprite;
                    entity.collider = Some(Collider::solid(NEW_BOX));
                    entity.character = Some(Box::new(Character {
                        top_down: true,
                        ..Character::default()
                    }));
                }
                Self::WalkingEnemy => {
                    entity.look = sprite;
                    entity.collider = Some(Collider::solid(NEW_BOX));
                }
                Self::Coin | Self::Checkpoint => {
                    entity.look = sprite;
                    entity.zone = Some(Zone {
                        shape: ZoneShape::Box {
                            size: [1.0, 1.0],
                            offset: [0.0, 0.5],
                        },
                        ..Zone::default()
                    });
                }
                Self::Trigger => entity.zone = Some(Zone::default()),
                Self::Crate | Self::Ball | Self::Barrel => {
                    entity.look = sprite;
                    entity.collider = self.loose_collider();
                    entity.body = Some(Box::default());
                }
            }
        };
        if let Some(entity) = world.get_mut(top) {
            made_here(entity);
        }
        match self {
            Self::PlatformerPlayer => follow_with_camera(&mut world, top),
            Self::MovingPlatform => platform_on_a_path(&mut world, top),
            _ => super::templates_joined::fill(self, &mut world, top),
        }
        world
    }
}

/// Makes an entity called `name` at `at` under `parent`, as `set` sets it.
pub(super) fn child(
    world: &mut World,
    parent: EntityId,
    name: &str,
    at: Transform,
    set: impl FnOnce(&mut game::world::Entity),
) -> EntityId {
    let id = world.spawn(name, at);
    if let Some(entity) = world.get_mut(id) {
        set(entity);
    }
    // Both were just made, so neither is missing nor the other's parent.
    let _ = world.set_parent(id, Some(parent));
    id
}

/// Gives `top` a child camera, the one the game looks through, following it.
fn follow_with_camera(world: &mut World, top: EntityId) {
    child(world, top, "Camera", Transform::default(), |camera| {
        camera.camera = Some(Box::new(Camera {
            active: true,
            follows: Some(top),
            ..Camera::default()
        }));
    });
}

/// Puts a path and a platform following it under `top`, side by side, so
/// the platform never carries its own path away.
fn platform_on_a_path(world: &mut World, top: EntityId) {
    let path = child(world, top, "Path", Transform::default(), |path| {
        path.path = Some(Path {
            points: vec![[-2.0, 0.0], [2.0, 0.0]],
            closed: false,
        });
    });
    child(
        world,
        top,
        "Platform",
        Transform::at([-2.0, 0.0]),
        |platform| {
            platform.look = Some(Look::new(NO_PICTURE));
            platform.collider = Some(Collider {
                carries: true,
                walked_over: Vec::new(),
                ..Collider::solid(Shape::Box {
                    size: [2.0, 0.5],
                    offset: [0.0, 0.25],
                })
            });
            platform.follows = Some(Box::new(Follows {
                path: Some(path),
                speed: 2.0,
                ..Follows::default()
            }));
        },
    );
}

const WALKER: &str = r#"-- {M}: walks back and forth, turning at walls and at the edges of platforms.
import Hit from "game";

module {M} {
    float speed: 2 (0..10, "How fast it walks, in units a second");
    float fall: 10 (0..40, "How fast it falls, in units a second");
    private float way: 1;
    update {
        Vector2 middle: entity.position + [0, 0.5];
        Vector2 front: middle + [way * 0.6, 0];
        Hit ground: entity.lineTrace(front, front + [0, -0.75]);
        Hit wall: entity.lineTrace(middle, front);
        is entity.isOnGround() && (ground == nothing || wall != nothing)? then {
            way: -way;                    -- the edge of a platform, or a wall
            entity.mirrored: way < 0;
        }
        entity.move([way * speed, -fall] * delta);
    }
}
end
"#;

const COIN: &str = r#"-- {M}: goes when the player touches it. {M}Count.total is what's been collected.
import Entity, Tag from "game";

export single module {M}Count {
    int total: 0;
}

module {M} {
    int worth: 1 (1..100, "What it's worth");
    link entity.Entered: touched;
    method touched(Entity who) {
        is who.hasTag(Tag.Player)? then {
            {M}Count.total +: worth;
            entity.remove();
        }
    }
}
end
"#;

const TRIGGER: &str = r#"-- {M}: a zone that hears what comes in and goes out. Fill in what it does.
import Entity from "game";

module {M} {
    link entity.Entered: entered;
    link entity.Exited: exited;
    method entered(Entity who) {
        print("something came in at {who.position}");
    }
    method exited(Entity who) {
        print("something went out at {who.position}");
    }
}
end
"#;

const CHECKPOINT: &str = r#"-- {M}: remembers where the player last walked through one, in {M}Reached.
import Entity, Tag from "game";

single module {M}Reached {
    bool any: false;
    Vector2 point: [0, 0];
}

module {M} {
    link entity.Entered: reached;
    method reached(Entity who) {
        is who.hasTag(Tag.Player)? then {
            {M}Reached.any: true;
            {M}Reached.point: entity.position;
        }
    }
}
end
"#;

#[cfg(test)]
#[path = "templates_tests.rs"]
mod tests;
