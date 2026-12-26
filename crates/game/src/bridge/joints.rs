//! Joints in game code: joining an entity's body to another's or to a place,
//! its motor, limits and spring, and how it is: how far it's turned, how
//! hard it's pulled. In game code, methods and fields of `Entity`, and the
//! event `JointBroke`.

use super::context::{Context, context, from_number, real, to_number, wide};
use crate::joints::{Is, Joint, joint_problem};
use crate::world::EntityId;
use cas::mlua::{self, Lua};

/// Its state in game code's library.
pub(super) fn library() -> String {
    let kinds: Vec<&str> = Is::ALL.into_iter().map(Is::name).collect();
    format!(
        "-- What a joint is: what the two it joins can still do.\nexport state JointKind = [{}];\n",
        kinds.join(", ")
    )
}

/// Its event in game code's `Entity`.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent when its joint is pulled apart.
    event JointBroke();
";

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- Whether its joint holds. Off, it lets go; on again, it joins them as they stand then.
        bool jointOn: true;
        -- What its joint joins it to, or nothing for a place in the world.
        Entity jointTo: nothing;
        -- How fast its joint's motor goes: degrees a second for one that turns, units for one that slides.
        float motorSpeed: 0;
        -- How hard the motor pushes.
        float motorStrength: 0;
";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str = "    -- Joins its body to another's as the two stand, or to the world where it is. At is where on it.
    method joinTo(Entity other: nothing, JointKind kind: JointKind.Pin, Vector2 at: [0, 0]) { }
    -- Takes its joint away.
    method unjoin() { }
    -- How far its joint has turned since it was joined, in degrees, whole turns counted.
    method float jointAngle() { return 0; }
    -- How long its joint is, or how far along it's slid.
    method float jointLength() { return 0; }
    -- How hard its joint is pulled.
    method float jointPull() { return 0; }
    -- Whether its joint is as far as it goes.
    method bool jointAtLimit() { return false; }
    -- How far its joint goes: degrees for one that turns, units for the rest.
    method setJointLimits(float least, float most) { }
    -- How its joint springs: how many times a second, and how quickly it stops, from 0 to 1.
    method setJointSpring(float often, float stops: 0.5) { }
    -- How hard its joint is pulled when it breaks: nothing for never.
    method setJointBreaks(float pull: nothing) { }
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids = E.ids

local function check(problem)
	if problem ~= nil then
		V.stop(problem)
	end
end

local function number(id, name: string)
	local value, problem = engine.joint_number(id, name)
	check(problem)
	return value
end

return {
	get = {
		jointOn = function(id)
			return number(id, "jointOn") ~= 0
		end,
		jointTo = function(id)
			local to = engine.joined_to(id)
			return if to == nil then nil else E.entity(to)
		end,
		motorSpeed = function(id)
			return number(id, "motorSpeed")
		end,
		motorStrength = function(id)
			return number(id, "motorStrength")
		end,
	},
	set = {
		jointOn = function(id, value)
			check(engine.set_joint(id, "jointOn", if value then 1 else 0, nil))
		end,
		jointTo = function(id, value)
			check(engine.join_again(id, ids[value]))
		end,
		motorSpeed = function(id, value)
			check(engine.set_joint(id, "motorSpeed", value or 0, nil))
		end,
		motorStrength = function(id, value)
			check(engine.set_joint(id, "motorStrength", value or 0, nil))
		end,
	},
	entity = {
		joinTo = function(e, other, kind, at)
			local x, y = 0, 0
			if at ~= nil then
				x, y = at.x, at.y
			end
			check(engine.join_to(ids[e], ids[other], if kind == nil then "Pin" else V.option_path(kind), x, y))
		end,
		unjoin = function(e)
			engine.unjoin(ids[e])
		end,
		jointAngle = function(e)
			return engine.joint_now(ids[e], "angle")
		end,
		jointLength = function(e)
			return engine.joint_now(ids[e], "along")
		end,
		jointPull = function(e)
			return engine.joint_now(ids[e], "pull")
		end,
		jointAtLimit = function(e)
			return engine.joint_now(ids[e], "limit") ~= 0
		end,
		setJointLimits = function(e, least, most)
			check(engine.set_joint(ids[e], "limits", least or 0, most or 0))
		end,
		setJointSpring = function(e, often, stops)
			check(engine.set_joint(ids[e], "springs", often or 0, stops or 0.5))
		end,
		setJointBreaks = function(e, pull)
			check(engine.set_joint(ids[e], "breaks", pull, nil))
		end,
	},
}
"#;

fn joint_of(c: &Context, id: f64) -> Result<(EntityId, Joint), String> {
    let gone = || "That entity isn't there any more.".to_string();
    let id = from_number(&c.world, id).ok_or_else(gone)?;
    let entity = c.world.get(id).ok_or_else(gone)?;
    match &entity.joint {
        Some(joint) => Ok((id, (**joint).clone())),
        None => Err(format!(
            "{} has no joint: give it one with + Component › Joint, or join it with entity.joinTo( … ).",
            entity.name
        )),
    }
}

fn keep(c: &mut Context, id: EntityId, joint: Joint) -> Option<String> {
    if let Some(why) = joint_problem(&joint) {
        return Some(format!("Its joint can't be so: {why}."));
    }
    c.world.get_mut(id)?.joint = Some(Box::new(joint));
    None
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(
        lua,
        engine,
        "joint_number",
        |lua, (id, name): (f64, String)| {
            context(lua, |c| match joint_of(c, id) {
                Ok((_, joint)) => {
                    let [speed, strength] = joint.motor.unwrap_or_default();
                    let value = match name.as_str() {
                        "jointOn" => f64::from(u8::from(!joint.off)),
                        "motorSpeed" => wide(speed),
                        _ => wide(strength),
                    };
                    (Some(value), None)
                }
                Err(why) => (None, Some(why)),
            })
        }
    );
    call!(lua, engine, "set_joint", |lua,
                                     (id, name, one, two): (
        f64,
        String,
        Option<f64>,
        Option<f64>
    )| {
        context(lua, |c| {
            let (id, mut joint) = match joint_of(c, id) {
                Ok(found) => found,
                Err(why) => return Some(why),
            };
            let (one, two) = (one.map(|v| v as f32), two.unwrap_or(0.0) as f32);
            let value = one.unwrap_or(0.0);
            let [speed, strength] = joint.motor.unwrap_or([0.0, 100.0]);
            match name.as_str() {
                "jointOn" => {
                    c.world.set_joint_on(id, value != 0.0);
                    return None;
                }
                "motorSpeed" => joint.motor = Some([value, strength]),
                "motorStrength" => joint.motor = Some([speed, value]),
                "limits" => joint.limits = Some([value, two]),
                "springs" => joint.springs = Some([value, two]),
                _ => joint.breaks = one,
            }
            keep(c, id, joint)
        })
    });
    call!(lua, engine, "joined_to", |lua, id: f64| {
        context(lua, |c| {
            let (_, joint) = joint_of(c, id).ok()?;
            let to = joint.to.filter(|to| c.world.get(*to).is_some())?;
            Some(to_number(to))
        })
    });
    // Joins it to another, as the joint it has.
    call!(
        lua,
        engine,
        "join_again",
        |lua, (id, to): (f64, Option<f64>)| {
            context(lua, |c| {
                let (id, joint) = match joint_of(c, id) {
                    Ok(found) => found,
                    Err(why) => return Some(why),
                };
                let to = to.and_then(|to| from_number(&c.world, to));
                let joint = Joint {
                    to,
                    held: None,
                    ..joint
                };
                keep(c, id, joint)
            })
        }
    );
    call!(lua, engine, "join_to", |lua,
                                   (id, to, kind, x, y): (
        f64,
        Option<f64>,
        String,
        f64,
        f64
    )| {
        let [x, y] = real("entity.joinTo", [x, y])?;
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let to = to.and_then(|to| from_number(&c.world, to));
            if to == Some(id) {
                return Some(
                    "entity.joinTo( … ) joins it to another entity, not itself.".to_string(),
                );
            }
            let joint = Joint {
                to,
                at: [x as f32, y as f32],
                ..Joint::new(Is::named(&kind).unwrap_or_default())
            };
            keep(c, id, joint)
        })
    });
    call!(lua, engine, "unjoin", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            c.world.get_mut(id)?.joint = None;
            Some(())
        })
        .map(|_| ())
    });
    call!(
        lua,
        engine,
        "joint_now",
        |lua, (id, what): (f64, String)| {
            context(lua, |c| {
                let id = from_number(&c.world, id)?;
                let now = c.world.joint_now(id)?;
                Some(match what.as_str() {
                    "angle" => f64::from(now.angle),
                    "along" => f64::from(now.along),
                    "pull" => f64::from(now.pull),
                    _ => f64::from(u8::from(now.at_limit)),
                })
            })
            .map(|value| value.unwrap_or(0.0))
        }
    );
    Ok(())
}
