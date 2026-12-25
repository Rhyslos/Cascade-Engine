# Light, trails and palettes

> A lamp in the dark, a streak behind a sword, and a slime in other colours.

## When to use it
Three small things that change how something looks, without drawing it again.

## Light
1. Pick an entity, and choose **+ Component › Light**.
2. Set how far it **Reaches**, its **Colour**, and whether it **Flickers**, as a flame does.

A light only shows where it's dark. Code makes it so:

```cas
import World from "game";

module Evening {
    init {
        World.setLight([0.35, 0.4, 0.6]);
    }
}
end
```

White, `[1, 1, 1]`, is daylight. What stops light throws a shadow. `entity.lightOn: false;` puts a lamp out.

## Trails
1. Pick an entity, and choose **+ Component › Trail**.
2. Under **Kind**, choose **Copies** for a dash, or **Ribbon** for a sword or an arrow. A ribbon is drawn between two points, **From** and **To**.
3. Turn it on. A trail waits for you to say when:
   - **With an animation:** on the [Animations page](clips.md), tick the frames under **Trail**. It turns on the trail of what's held too, so a slash lights the sword.
   - **In code:** `entity.trailOn: true;`

![The Trail card](pictures/trail.png)
The card for a dash: fading copies of how the hero looked, in one colour.

```cas
import Action, Input from "game";

module Dash {
    update {
        entity.trailOn: Input.isHeld(Action.Dash);
    }
}
end
```

## Palettes
A palette shows a picture in other colours: a red slime and a blue one from the same green slime. It suits pixel art, which has few colours.

1. Pick an entity with a picture.
2. On its **Look** card, beside **Palette**, click **New…** and name it, such as `Frozen`.
3. The picture's colours are on the left, the most used first. Click one on the right to change it.
4. Choose the palette on any other entity's Look card too.

In code, `entity.palette: Palette.Frozen;` puts it on, and `entity.palette: nothing;` takes it off. They're listed in **File › Project settings › Palettes**.

## Tips and common problems
- **Problem:** a light can't be seen. **Why:** the level isn't dark. **Fix:** make it so with `World.setLight`.
- **Problem:** no trail shows. **Why:** it starts off, and copies only show behind something that moves. **Fix:** set `entity.trailOn: true;`, and move it.
- **Problem:** a palette changes nothing. **Why:** it changes exactly the colours it lists, and this picture has others. **Fix:** make one from this picture.

## Related
- [Effects](effects.md)
- [Looks for each season](sprite-sheets.md#a-look-for-each-season)
