# Skeletons

> Hang pictures on bones that turn, for arms that aim and legs that walk without drawing every frame.

## When to use it
For a character put together from parts: a soldier whose gun points at the mouse, a big boss. A small pixel character is usually easier as [animations](clips.md).

## How to use it
**Build it**
1. Draw the parts as pieces of one picture: body, head, upper arm, lower arm. Cut it with a [sprite sheet](sprite-sheets.md).
2. Choose **File › New skeleton…** and name it.
3. Click **+ Bone**. It hangs from the bone that's picked, so an arm hangs from the body.
4. Drag a picked bone's end to turn it, and its joint to move it.
5. Choose its **Picture** and piece. The **Pin** is the picture's pixel that sits on the joint.
6. Press `Ctrl + S`.

![The Skeleton page](pictures/skeleton.png)
A body, a head, an arm in two parts, and two legs.

**Make it move**
1. Click **+ Animation**, name it `Walk`, and set how long it is.
2. Turn the bones into a pose, and click **◆ Key**. Do this before you play the animation or go to another moment, or the pose is lost.
3. Drag along the timeline to a later moment, turn them again, and key again.

Between the poses, every bone turns smoothly.

**Put it on an entity:** **+ Component › Skeleton**, then choose the file and the animation it starts with.

## Settings of a bone
| Setting | What it does |
|---|---|
| **Drawn** | Whether it's in front of or behind the others. |
| **Reaches for** | Another bone its end holds on to. Its arm bends to reach it by itself, so two hands can hold one gun. |
| **Elbow** | Which way that bend goes. |
| **Limp, bends**, **Limp, thick** | How far it bends, and how thick it is, while it's [limp](breaking.md#fall-limp). |
| **Jiggles** | It swings as it's moved: 0 not at all, 1 loosely. For tails and hair. |

## In code
```cas
import Bone, BoneAnimation, Input from "game";

module Aim {
    update {
        entity.boneAnimation: BoneAnimation.Soldier.Walk;
        entity.aimBone(Bone.Soldier.Gun, Input.pointer());
    }
}
end
```

The animation moves the legs, and the gun follows the mouse. A bone that code turns stays where code put it, until `entity.releaseBone(…)` gives it back to the animation.

## Tips and common problems
- **Problem:** a pose you made is gone. **Why:** you played the animation, or went to another moment, without keying it. **Fix:** click **◆ Key** after each pose.
- **Problem:** turning an arm's bone in code does nothing. **Why:** it reaches for something, and follows that. **Fix:** turn what it holds.

## Related
- [Bones in game code](../game-code.md#bones)
