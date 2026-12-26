//! Bones in game code: the state `Bone` (each
//! skeleton's bones, `Bone.Soldier.Gun`), and an entity's skeleton turned
//! and read: `entity.turnBone`, `boneTurn`, `aimBone`, `boneAt` and
//! `boneEnd`, and the piece of its picture a bone shows, `setBonePiece`
//! and `bonePiece` (a gun swapped on an aiming arm); and the skeleton's
//! clip it plays, `entity.boneAnimation`, from the state `BoneAnimation` (each
//! skeleton's clips, `BoneAnimation.Soldier.Walk`). A bone code turns stays
//! where code put it while the clip moves the rest, until
//! `entity.releaseBone` hands it back. A bone's turn is from its parent's way, as on the Skeleton
//! page; places are in the world, its entity's move, turn, size and
//! mirroring included, so aiming works however the entity stands.

use super::context::{Context, context, from_number, real, wide};
use crate::skeletons::{Placed, Skeleton};
use crate::world::{EntityId, Transform};
use cas::mlua::{self, Lua};

/// An option standing in when the game has no skeletons with bones, so
/// `Bone` is always there to import.
const NO_BONES: &str = "NoBonesYet";

/// An option standing in when the game has no skeletons with clips, so
/// `BoneAnimation` is always there to import.
const NO_CLIPS: &str = "NoBoneAnimationsYet";

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str =
    "        -- The skeleton's animation it plays, or nothing to stop it.
        BoneAnimation boneAnimation: nothing;
";

/// Its methods in game code's `Entity`.
pub(super) const ENTITY_METHODS: &str = "    -- Turns a bone, in degrees from its parent's way.
    method turnBone(Bone bone, float degrees) { }
    -- Hands a bone back to the animation, after code turned it.
    method releaseBone(Bone bone) { }
    -- How far a bone is turned, in degrees.
    method float boneTurn(Bone bone) { return 0; }
    -- Turns a bone to point at a place in the world.
    method aimBone(Bone bone, Vector2 point) { }
    -- Where a bone starts, in the world.
    method Vector2 boneAt(Bone bone) { return [0, 0]; }
    -- Where a bone ends, in the world.
    method Vector2 boneEnd(Bone bone) { return [0, 0]; }
    -- Changes the piece of its picture a bone shows.
    method setBonePiece(Bone bone, Piece piece) { }
    -- The piece of its picture a bone shows.
    method Piece bonePiece(Bone bone) { return nothing; }
    -- Gives all its bones over to the physics: it falls down limp, from the pose and speed it has.
    -- Stiff, from 0 to 1, is how much it pulls back towards its animation.
    method goLimp(float stiff: 0) { }
    -- Has one bone, and what hangs from it, go limp while the rest goes on: an arm, a tail.
    method loosen(Bone bone, float stiff: 0) { }
    -- Knocks a bone back, as a hit does: it and those round it bend with the blow, and go back to
    -- the animation in so many seconds.
    method stagger(Bone bone, Vector2 knock, float seconds: 0.6) { }
    -- Has its limp bones go back to its animation over so many seconds, on its feet where it lies.
    method getUp(float seconds: 0.5) { }
    -- Whether any of its bones are limp.
    method bool isLimp() { return false; }
    -- A limp bone's body, to knock or hold it by, or nothing while it isn't limp.
    method Entity limb(Bone bone) { return nothing; }
";

/// Its states in game code's library: `skeletons` are each skeleton's
/// name and its bones' names, `clips` each skeleton's name and its clips'.
pub(super) fn library(
    skeletons: &[(String, Vec<String>)],
    clips: &[(String, Vec<String>)],
) -> String {
    format!(
        "-- The bones of the game's skeletons, by skeleton, as made on the Skeleton page.
export state Bone = [{}];
-- The animations of the game's skeletons, by skeleton, as made on the Skeleton page.
export state BoneAnimation = [{}];
",
        groups(skeletons, NO_BONES),
        groups(clips, NO_CLIPS)
    )
}

/// Names grouped by skeleton, `Soldier [Gun, Arm]`, leaving out names
/// Cas can't use and skeletons left with none: `none` if none is left.
fn groups(skeletons: &[(String, Vec<String>)], none: &str) -> String {
    let usable = |n: &String| super::usable_action(n);
    let groups: Vec<String> = skeletons
        .iter()
        .filter(|(n, _)| usable(n))
        .filter_map(|(name, bones)| {
            let bones: Vec<&str> = bones
                .iter()
                .filter(|b| usable(b))
                .map(String::as_str)
                .collect();
            (!bones.is_empty()).then(|| format!("{name} [{}]", bones.join(", ")))
        })
        .collect();
    if groups.is_empty() {
        none.to_string()
    } else {
        groups.join(", ")
    }
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local ids, named, option = E.ids, E.named, E.option
local LIKE = "a skeleton's bones, like `Bone.Soldier.Gun`"

local function check(problem)
	if problem ~= nil then
		V.stop(problem)
	end
end

local CLIP_LIKE = "a skeleton's animations, like `BoneAnimation.Soldier.Walk`"

return {
	get = {
		boneAnimation = function(id)
			return option("BoneAnimation", engine.bone_clip(id))
		end,
	},
	set = {
		-- `nothing` stops the clip: the bones stand as the file has them.
		boneAnimation = function(id, value)
			local path = if value == nil then nil else named(value, "entity.boneAnimation", CLIP_LIKE)
			check(engine.set_bone_clip(id, path))
		end,
	},
	entity = {
		turnBone = function(e, bone, degrees)
			check(engine.turn_bone(ids[e], named(bone, "entity.turnBone( … )", LIKE), degrees))
		end,
		-- Hands the bone back to the clip, or to the skeleton file.
		releaseBone = function(e, bone)
			check(engine.release_bone(ids[e], named(bone, "entity.releaseBone( … )", LIKE)))
		end,
		boneTurn = function(e, bone)
			local turn, problem = engine.bone_turn(ids[e], named(bone, "entity.boneTurn( … )", LIKE))
			check(problem)
			return turn
		end,
		aimBone = function(e, bone, point)
			check(engine.aim_bone(ids[e], named(bone, "entity.aimBone( … )", LIKE), point.x, point.y))
		end,
		boneAt = function(e, bone)
			local x, y, _, _, problem = engine.bone_place(ids[e], named(bone, "entity.boneAt( … )", LIKE))
			check(problem)
			return E.v2(x, y)
		end,
		boneEnd = function(e, bone)
			local _, _, x, y, problem = engine.bone_place(ids[e], named(bone, "entity.boneEnd( … )", LIKE))
			check(problem)
			return E.v2(x, y)
		end,
		-- `nothing` shows the bone's whole picture.
		setBonePiece = function(e, bone, piece)
			local path = named(bone, "entity.setBonePiece( … )", LIKE)
			check(engine.set_bone_piece(ids[e], path, if piece == nil then nil else V.option_path(piece)))
		end,
		goLimp = function(e, stiff)
			check(engine.go_limp(ids[e], nil, "all", stiff or 0, nil))
		end,
		loosen = function(e, bone, stiff)
			check(engine.go_limp(ids[e], named(bone, "entity.loosen( … )", LIKE), "from", stiff or 0, nil))
		end,
		stagger = function(e, bone, knock, seconds)
			local path = named(bone, "entity.stagger( … )", LIKE)
			if knock == nil then
				V.stop("entity.stagger( … ) was given no knock: give it one across and up, like `[4, 1]`.")
			end
			check(engine.go_limp(ids[e], path, "about", 0.6, seconds or 0.6))
			local limb = engine.limb(ids[e], path)
			if limb ~= nil then
				engine.body_knock(limb, knock.x, knock.y, nil, nil, false, false)
			end
		end,
		getUp = function(e, seconds)
			engine.get_up(ids[e], seconds or 0.5)
		end,
		isLimp = function(e)
			return engine.is_limp(ids[e])
		end,
		limb = function(e, bone)
			local limb = engine.limb(ids[e], named(bone, "entity.limb( … )", LIKE))
			return if limb == nil then nil else E.entity(limb)
		end,
		bonePiece = function(e, bone)
			local piece, problem = engine.bone_piece(ids[e], named(bone, "entity.bonePiece( … )", LIKE))
			check(problem)
			return option("Piece", piece)
		end,
	},
}
"#;

/// The skeleton an entity wears and the place of the bone `path`
/// (`Soldier.Gun`) in it, or why game code can't use it, in plain words.
fn found<'a>(c: &'a Context, id: EntityId, path: &str) -> Result<(&'a Skeleton, usize), String> {
    let entity = c
        .world
        .get(id)
        .ok_or_else(|| "That entity isn't there any more.".to_string())?;
    let name = &entity.name;
    let (group, bone) = path.split_once('.').unwrap_or(("", path));
    let Some(on) = &entity.skeleton else {
        return Err(format!(
            "{name} has no skeleton, so it has no bone {bone}: give it one with + Component › Skeleton."
        ));
    };
    let Some((worn, skeleton)) = c.skeletons.get(&on.file) else {
        return Err(format!(
            "{name}'s skeleton file can't be read, so its bones can't be moved: see Problems."
        ));
    };
    if worn != group {
        let example = skeleton
            .bones
            .first()
            .map(|b| format!(", such as `Bone.{worn}.{}`", b.name))
            .unwrap_or_default();
        return Err(format!(
            "{name} wears the skeleton {worn}, and `Bone.{path}` is one of {group}'s bones. Use one of {worn}'s{example}."
        ));
    }
    let at = skeleton
        .find(bone)
        .ok_or_else(|| format!("{worn} has no bone {bone} any more: it was renamed or removed."))?;
    Ok((skeleton, at))
}

/// Every bone of the skeleton `id` wears placed with its turns from game
/// code, and where the entity stands.
fn posed(c: &Context, id: EntityId, skeleton: &Skeleton) -> Option<(Vec<Placed>, Transform)> {
    let on = c.world.get(id)?.skeleton.as_deref()?;
    Some((
        skeleton.pose(&on.turns_at(skeleton, c.time())),
        c.world.world_transform(id)?,
    ))
}

/// A point of a skeleton (in its pixels) in the world.
fn in_world(placed: &Transform, per_unit: f32, point: [f32; 2]) -> [f32; 2] {
    let per_unit = per_unit.max(f32::EPSILON);
    placed
        .then(&Transform::at([point[0] / per_unit, point[1] / per_unit]))
        .position
}

/// A point in the world in a skeleton's pixels, its entity standing at
/// `placed`.
fn in_skeleton(placed: &Transform, per_unit: f32, point: [f32; 2]) -> [f32; 2] {
    let [x, y] = placed.into_local(point);
    [x * per_unit, y * per_unit]
}

/// The skeleton's clip `path` (`Soldier.Walk`) for entity `id`, by its
/// name, or why game code can't play it, in plain words.
fn clip_found(c: &Context, id: EntityId, path: &str) -> Result<String, String> {
    let entity = c
        .world
        .get(id)
        .ok_or_else(|| "That entity isn't there any more.".to_string())?;
    let name = &entity.name;
    let (group, clip) = path.split_once('.').unwrap_or(("", path));
    let Some(on) = &entity.skeleton else {
        return Err(format!(
            "{name} has no skeleton, so it can't play the bone animation {clip}: give it one with + Component › Skeleton."
        ));
    };
    let Some((worn, skeleton)) = c.skeletons.get(&on.file) else {
        return Err(format!(
            "{name}'s skeleton file can't be read, so its animations can't play: see Problems."
        ));
    };
    if worn != group {
        let example = skeleton
            .clips
            .first()
            .map(|b| format!(", such as `BoneAnimation.{worn}.{}`", b.name))
            .unwrap_or_else(|| format!(": {worn} has none yet, made under its Skeleton page"));
        return Err(format!(
            "{name} wears the skeleton {worn}, and `BoneAnimation.{path}` is one of {group}'s animations. Use one of {worn}'s{example}."
        ));
    }
    skeleton
        .find_clip(clip)
        .map(|_| clip.to_string())
        .ok_or_else(|| {
            format!("{worn} has no animation {clip} any more: it was renamed or removed.")
        })
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // The skeleton's clip an entity plays, as `BoneAnimation`'s path.
    call!(lua, engine, "bone_clip", |lua, id: f64| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let on = c.world.get(id)?.skeleton.as_deref()?;
            let (worn, _) = c.skeletons.get(&on.file)?;
            Some(format!("{worn}.{}", on.clip.as_ref()?))
        })
    });
    call!(lua, engine, "set_bone_clip", |lua,
                                         (id, path): (
        f64,
        Option<String>
    )| {
        let now = context(lua, |c| c.time())?;
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return Some("That entity isn't there any more.".to_string());
            };
            let clip = match path {
                None => None,
                Some(path) => match clip_found(c, id, &path) {
                    Ok(clip) => Some(clip),
                    Err(why) => return Some(why),
                },
            };
            // The clip playing carries on; another starts from its start.
            if let Some(on) = c.world.get_mut(id).and_then(|e| e.skeleton.as_deref_mut())
                && on.clip != clip
            {
                on.clip = clip;
                on.started = now;
            }
            c.changed.insert(id);
            None
        })
    });
    // Has bones go limp: all, one and what hangs from it, or those about it.
    call!(
        lua,
        engine,
        "go_limp",
        |lua, (id, path, which, stiff, lasts): (f64, Option<String>, String, f64, Option<f64>)| {
            let [stiff, lasts] = real("entity.goLimp", [stiff, lasts.unwrap_or(-1.0)])?;
            context(lua, |c| {
                use crate::limp::Which;
                let Some(id) = from_number(&c.world, id) else {
                    return Some("That entity isn't there any more.".to_string());
                };
                let on = c.world.get(id).and_then(|e| e.skeleton.as_deref());
                let Some(on) = on else {
                    let name = c.world.get(id).map_or("It", |e| e.name.as_str());
                    return Some(format!(
                        "{name} has no skeleton to go limp: give it one with + Component › Skeleton."
                    ));
                };
                let file = on.file.clone();
                let bone = match path.as_deref().map(|path| found(c, id, path)) {
                    None => None,
                    Some(Ok((skeleton, at))) => Some(skeleton.bones[at].name.clone()),
                    Some(Err(why)) => return Some(why),
                };
                let (time, per_unit) = (c.time(), c.per_unit);
                let Some((_, skeleton)) = c.skeletons.get(&file) else {
                    return Some("Its skeleton file can't be read: see Problems.".to_string());
                };
                let which = match (bone.as_deref(), which.as_str()) {
                    (Some(bone), "about") => Which::About(bone),
                    (Some(bone), _) => Which::From(bone),
                    (None, _) => Which::All,
                };
                let how = (stiff as f32, (lasts >= 0.0).then_some(lasts as f32));
                c.world.go_limp(id, skeleton, which, how, time, per_unit);
                c.changed.insert(id);
                None
            })
        }
    );
    call!(lua, engine, "get_up", |lua, (id, seconds): (f64, f64)| {
        let [seconds] = real("entity.getUp", [seconds])?;
        context(lua, |c| {
            if let Some(id) = from_number(&c.world, id) {
                let per_unit = c.per_unit;
                c.world
                    .get_up(id, seconds.clamp(0.0, 60.0) as f32, per_unit);
                c.changed.insert(id);
            }
        })
    });
    call!(lua, engine, "is_limp", |lua, id: f64| {
        context(lua, |c| {
            from_number(&c.world, id).is_some_and(|id| c.world.is_limp(id))
        })
    });
    call!(lua, engine, "limb", |lua, (id, path): (f64, String)| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let bone = path.rsplit('.').next().unwrap_or(&path);
            c.world.limb(id, bone).map(super::context::to_number)
        })
    });
    call!(lua, engine, "turn_bone", |lua,
                                     (id, path, degrees): (
        f64,
        String,
        f64
    )| {
        let [degrees] = real("entity.turnBone", [degrees])?;
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return Some("That entity isn't there any more.".to_string());
            };
            let name = match found(c, id, &path) {
                Ok((skeleton, at)) => skeleton.bones[at].name.clone(),
                Err(why) => return Some(why),
            };
            if let Some(on) = c.world.get_mut(id).and_then(|e| e.skeleton.as_deref_mut()) {
                on.turns.insert(name, degrees as f32);
            }
            c.changed.insert(id);
            None
        })
    });
    call!(
        lua,
        engine,
        "release_bone",
        |lua, (id, path): (f64, String)| {
            context(lua, |c| {
                let Some(id) = from_number(&c.world, id) else {
                    return Some("That entity isn't there any more.".to_string());
                };
                let name = match found(c, id, &path) {
                    Ok((skeleton, at)) => skeleton.bones[at].name.clone(),
                    Err(why) => return Some(why),
                };
                if let Some(on) = c.world.get_mut(id).and_then(|e| e.skeleton.as_deref_mut()) {
                    on.turns.remove(&name);
                }
                c.changed.insert(id);
                None
            })
        }
    );
    call!(lua, engine, "set_bone_piece", |lua,
                                          (id, path, piece): (
        f64,
        String,
        Option<String>
    )| {
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return Some("That entity isn't there any more.".to_string());
            };
            let name = match found(c, id, &path) {
                Ok((skeleton, at)) => skeleton.bones[at].name.clone(),
                Err(why) => return Some(why),
            };
            if let Some(on) = c.world.get_mut(id).and_then(|e| e.skeleton.as_deref_mut()) {
                on.pieces.insert(name, piece);
            }
            c.changed.insert(id);
            None
        })
    });
    call!(
        lua,
        engine,
        "bone_piece",
        |lua, (id, path): (f64, String)| {
            context(lua, |c| {
                let Some(id) = from_number(&c.world, id) else {
                    return (None, Some("That entity isn't there any more.".to_string()));
                };
                match found(c, id, &path) {
                    Ok((skeleton, at)) => {
                        let bone = &skeleton.bones[at];
                        let piece = c
                            .world
                            .get(id)
                            .and_then(|e| e.skeleton.as_deref()?.piece(bone).map(str::to_string));
                        (piece, None)
                    }
                    Err(why) => (None, Some(why)),
                }
            })
        }
    );
    call!(
        lua,
        engine,
        "bone_turn",
        |lua, (id, path): (f64, String)| {
            context(lua, |c| {
                let Some(id) = from_number(&c.world, id) else {
                    return (None, Some("That entity isn't there any more.".to_string()));
                };
                match found(c, id, &path) {
                    Ok((skeleton, at)) => {
                        let bone = &skeleton.bones[at];
                        let turn = c
                            .world
                            .get(id)
                            .and_then(|e| {
                                let on = e.skeleton.as_deref()?;
                                on.turns_at(skeleton, c.time()).get(&bone.name).copied()
                            })
                            .unwrap_or(bone.turn);
                        (Some(wide(turn)), None)
                    }
                    Err(why) => (None, Some(why)),
                }
            })
        }
    );
    call!(lua, engine, "aim_bone", |lua,
                                    (id, path, x, y): (
        f64,
        String,
        f64,
        f64
    )| {
        let [x, y] = real("entity.aimBone", [x, y])?;
        context(lua, |c| {
            let Some(id) = from_number(&c.world, id) else {
                return Some("That entity isn't there any more.".to_string());
            };
            let (skeleton, at) = match found(c, id, &path) {
                Ok(found) => found,
                Err(why) => return Some(why),
            };
            let (placed, stands) = posed(c, id, skeleton)?;
            let point = in_skeleton(&stands, c.per_unit, [x as f32, y as f32]);
            let bone = &skeleton.bones[at];
            let start = placed[at].start;
            let parent_way = bone
                .parent
                .as_deref()
                .and_then(|p| skeleton.find(p))
                .and_then(|p| placed.get(p))
                .map_or(0.0, |p| p.angle);
            let way = (point[1] - start[1])
                .atan2(point[0] - start[0])
                .to_degrees();
            let turn = (way - parent_way + 180.0).rem_euclid(360.0) - 180.0;
            let name = bone.name.clone();
            if let Some(on) = c.world.get_mut(id).and_then(|e| e.skeleton.as_deref_mut()) {
                on.turns.insert(name, turn);
            }
            c.changed.insert(id);
            None
        })
    });
    call!(
        lua,
        engine,
        "bone_place",
        |lua, (id, path): (f64, String)| {
            context(lua, |c| {
                let Some(id) = from_number(&c.world, id) else {
                    return (
                        None,
                        None,
                        None,
                        None,
                        Some("That entity isn't there any more.".to_string()),
                    );
                };
                let (skeleton, at) = match found(c, id, &path) {
                    Ok(found) => found,
                    Err(why) => return (None, None, None, None, Some(why)),
                };
                let Some((placed, stands)) = posed(c, id, skeleton) else {
                    return (None, None, None, None, None);
                };
                let [sx, sy] = in_world(&stands, c.per_unit, placed[at].start);
                let [ex, ey] = in_world(&stands, c.per_unit, placed[at].end);
                (
                    Some(wide(sx)),
                    Some(wide(sy)),
                    Some(wide(ex)),
                    Some(wide(ey)),
                    None,
                )
            })
        }
    );
    Ok(())
}
