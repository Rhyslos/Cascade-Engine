# Character

> A ready-made way to run, jump and fall, or to walk every way, with settings for how it feels.

## When to use it
For the player of a platformer or of a game seen from above. It moves by itself, with no code. To write the moving yourself, see [Moving a player](moving-a-player.md).

## How to use it
1. Start from the **Platformer player** or **Top-down player** [template](saved-entities.md), or give an entity a box collider and choose **+ Component › Character**.
2. Choose **Seen from**: **The side** or **Above**.
3. Play, and change the numbers until it feels right.

![A picked character's jump, drawn in the view](pictures/character-jump.png)
While it's picked, the view draws its jump: how high, how far, and how long after an edge it can still jump. Build levels to fit it.

## Settings
![The Character card](pictures/character-card.png)
The numbers a new character has.

| Setting | What it does |
|---|---|
| **Run speed** | Units a second. |
| **Speeds up**, **Slows down** | How long it takes to reach full speed, and to stop. Longer feels heavier, or like ice. |
| **Height**, **Time up** | How high it jumps, and how long it takes to get there. How hard it falls follows from the two. |
| **Lower jump when let go** | A quick tap jumps lower. |
| **After edge** | A jump still works this long after running off an edge. Players never notice it, and miss it when it's gone. |
| **Early press** | A jump pressed this long before landing happens as it lands. |
| **Falls at** | The fastest it falls. |
| **Climbs** | How high a step it walks up without jumping. A lip of two pixels never stops it. |
| **Its own steepest slope** | Steeper is a wall to it. Without one, the project's counts. |
| **As fast along slopes** | The same speed up and down a hill as on the flat. |
| **Its up is the way it's turned** | For walking round a planet. |
| **Pushes** | The heaviest thing it can push along level ground. |
| **Weight**, **Stands firm** | What it takes to shove it, and how hard it presses on a seesaw. |
| **Keeps** | The speed it leaves a moving platform with. |
| **Moves with**, **Jump** | The [actions](project-settings.md#the-games-keys) it listens to. |

Down and Jump together drops through a one-way platform.

## Among bodies
It pushes [crates](physics.md) that aren't too heavy, stands on piles, rides lifts and swims in [water](areas.md). Something heavy coming at it shoves it, and a lift that would crush it sends `Crushed`. It slides on whatever grips less than 0.4, such as Ice.

To be thrown about as a crate is, give it a **Body** as well.

This is **Full** movement, which new projects have. A project from before there were bodies is on **Legacy**, and plays as it did, until you change it in **File › Project settings › Physics**.

## In code
```cas
module Feet {
    link entity.Jumped: jumped;
    link entity.Landed: landed;
    method jumped() {
        print("up");
    }
    method landed() {
        print("down");
    }
}
end
```

- **`entity.push([-8, 6]);`** knocks it back.
- **`entity.characterOn: false;`** stops it, for code to move it: on a ladder, or in a story scene.
- **`entity.isOnGround()`**, **`hitWall()`** and **`hitCeiling()`** say what it touches.

## Tips and common problems
- **Problem:** it doesn't move. **Why:** it has no box collider, or the game is held. **Fix:** **+ Component › Collider**.
- **Problem:** the jump feels floaty. **Fix:** make **Time up** smaller, and leave **Height** as it is.

## Related
- [Moving a player](moving-a-player.md)
- [Animations](clips.md), for the walk itself
