//! The entity templates made of bodies joined together: a door, a seesaw, a
//! bridge, a chain, a cart, a lift and a swinging axe.

use super::templates::{Template, child};
use game::body::Body;
use game::colliders::{Collider, Shape};
use game::joints::{Is, Joint};
use game::world::{Entity, EntityId, Look, NO_PICTURE, Transform, World};

fn boxed(size: [f32; 2], offset: [f32; 2]) -> Shape {
    Shape::Box { size, offset }
}

/// Makes `entity` a body shaped `shape` weighing `weight`, joined as `joint`
/// says.
fn loose(entity: &mut Entity, shape: Shape, weight: f32, joint: Option<Joint>) {
    entity.look = Some(Look::new(NO_PICTURE));
    entity.collider = Some(Collider {
        turns: true,
        ..Collider::solid(shape)
    });
    entity.body = Some(Box::new(Body {
        weight: Some(weight),
        ..Body::default()
    }));
    entity.joint = joint.map(Box::new);
}

fn pinned(at: [f32; 2], to: Option<EntityId>) -> Joint {
    Joint {
        at,
        to,
        ..Joint::new(Is::Pin)
    }
}

/// Makes `top` what `template` is, for one of these.
pub(super) fn fill(template: Template, world: &mut World, top: EntityId) {
    match template {
        Template::Bridge => return bridge(world, top),
        Template::Chain => return chain(world, top),
        Template::Cart => return cart(world, top),
        _ => {}
    }
    let Some(entity) = world.get_mut(top) else {
        return;
    };
    match template {
        Template::Door => {
            let hinge = Joint {
                limits: Some([-100.0, 100.0]),
                springs: Some([1.0, 0.7]),
                ..pinned([0.0, 2.0], None)
            };
            loose(entity, boxed([0.25, 2.0], [0.0, 1.0]), 1.0, Some(hinge));
        }
        Template::Seesaw => {
            let middle = Joint {
                limits: Some([-20.0, 20.0]),
                ..pinned([0.0, 0.0], None)
            };
            loose(entity, boxed([5.0, 0.25], [0.0, 0.125]), 2.0, Some(middle));
        }
        Template::Lift => {
            let rail = Joint {
                way: 90.0,
                limits: Some([0.0, 4.0]),
                motor: Some([0.0, 5_000.0]),
                ..Joint::new(Is::Slider)
            };
            loose(entity, boxed([2.0, 0.25], [0.0, 0.125]), 5.0, Some(rail));
        }
        Template::SwingingAxe => {
            let pivot = Joint {
                motor: Some([0.0, 20_000.0]),
                ..pinned([0.0, 3.5], None)
            };
            let half = [[0.08, 3.5], [0.08, 0.7], [0.9, 0.9], [0.6, 0.3]];
            let left = half.iter().rev().map(|[x, y]| [-x, *y]);
            let points = half
                .iter()
                .copied()
                .chain([[0.0, 0.0]])
                .chain(left)
                .collect();
            let holes = Vec::new();
            loose(entity, Shape::Outline { points, holes }, 5.0, Some(pivot));
            if let Some(body) = entity.body.as_mut() {
                body.gravity = 0.0;
            }
        }
        _ => {}
    }
}

/// Eight planks from end to end, sagging a little, held at both.
fn bridge(world: &mut World, top: EntityId) {
    const PLANKS: usize = 8;
    let end = |n: usize| {
        let along = n as f32 / PLANKS as f32 * 2.0 - 1.0;
        [along * 4.0, (along * along - 1.0) * 0.4]
    };
    let mut last = None;
    for n in 0..PLANKS {
        let ([x, y], [to_x, to_y]) = (end(n), end(n + 1));
        let (across, up) = (to_x - x, to_y - y);
        let long = across.hypot(up);
        let place = Transform {
            rotation: up.atan2(across),
            ..Transform::at([(x + to_x) / 2.0, (y + to_y) / 2.0])
        };
        let plank = child(world, top, &format!("Plank{}", n + 1), place, |plank| {
            let joint = pinned([-long / 2.0, 0.0], last);
            loose(plank, boxed([long, 0.2], [0.0, 0.0]), 2.0, Some(joint));
        });
        if n + 1 == PLANKS {
            child(world, plank, "End", Transform::default(), |held| {
                held.joint = Some(Box::new(pinned([long / 2.0, 0.0], None)));
            });
        }
        last = Some(plank);
    }
}

/// Eight links hanging from the first.
fn chain(world: &mut World, top: EntityId) {
    const LONG: f32 = 0.5;
    let mut last = None;
    for n in 0..8 {
        let place = Transform::at([0.0, -LONG * (n as f32 + 0.5)]);
        let link = child(world, top, &format!("Link{}", n + 1), place, |link| {
            let joint = pinned([0.0, LONG / 2.0], last);
            loose(link, boxed([0.16, LONG], [0.0, 0.0]), 0.5, Some(joint));
        });
        last = Some(link);
    }
}

/// A box on two wheels.
fn cart(world: &mut World, top: EntityId) {
    if let Some(entity) = world.get_mut(top) {
        loose(entity, boxed([2.4, 0.5], [0.0, 0.75]), 3.0, None);
    }
    for (name, x) in [("BackWheel", -0.8), ("FrontWheel", 0.8)] {
        child(world, top, name, Transform::at([x, 0.4]), |wheel| {
            let joint = Joint {
                to: Some(top),
                ..Joint::new(Is::Wheel)
            };
            let radius = 0.4;
            let offset = [0.0, 0.0];
            loose(wheel, Shape::Circle { radius, offset }, 0.5, Some(joint));
        });
    }
}

/// The lift's code.
pub(super) const LIFT: &str = r#"-- {M}: goes up and down on its joint's motor, waiting at each end.
module {M} {
    float height: 4 (0..200, "How far up it goes, in units");
    float speed: 2 (0..20, "How fast it goes, in units a second");
    float waits: 1 (0..60, "How long it waits at each end, in seconds");
    private float way: 1;
    init {
        entity.setJointLimits(0, height);
        entity.motorSpeed: speed;
    }
    update {
        float along: entity.jointLength();
        bool there: (way > 0 && along > height - 0.02) || (way < 0 && along < 0.02);
        is there? then {
            way: -way;
            entity.motorSpeed: 0;
            after waits {
                entity.motorSpeed: way * speed;
            }
        }
    }
}
end
"#;

/// The swinging axe's code.
pub(super) const AXE: &str = r#"-- {M}: swings from side to side on its joint's motor.
module {M} {
    float swing: 60 (0..170, "How far it swings to each side, in degrees");
    float seconds: 2 (0.2..30, "How long it takes there and back");
    private float time: 0;
    update {
        time +: delta;
        float to: Maths.sin(time * 360 / seconds) * swing;
        entity.motorSpeed: (to - entity.jointAngle()) * 20;
    }
}
end
"#;
