# Draw order

> What's in front of what.

## When to use it
When something is drawn behind what it should be in front of, or when people in a game seen from above should walk behind a tree and out again.

## How to use it
A project has three **draw layers**, and a higher one is always in front:

1. **Foreground**: things in front of everything.
2. **Default**: where things go unless you say otherwise. It's sorted by where things stand: whoever stands lower on the screen is in front.
3. **Background**: skies and hills.

Pick an entity and open its **Draw order** card:

| Setting | What it does |
|---|---|
| **Layer** | Which draw layer it's on. A child that doesn't choose is drawn with its parent, just in front of it. |
| **Order** | A higher number is in front, on the same layer. |
| **Sort point** | How far above its feet the line is that it's sorted by. A house sorted by its front wall lets people walk behind it. |

Right-click an entity for **Bring to front**, **Bring forward**, **Send backward** and **Send to back**.

Add, rename and move the layers in **File › Project settings › Draw layers**.

A tile map that doesn't choose a layer is ground: behind everything else. One on a layer that's sorted is sorted cell by cell, so painted walls hide what's behind them. A painted tree or house needs no layer: on its [sprite sheet](sprite-sheets.md#settings-of-a-piece), tick **Stands up**, and people walk behind it and in front of it.

## Tips and common problems
- **Problem:** a character walks in front of a tree when it should be behind it. **Why:** the tree is sorted by its lowest pixel. **Fix:** raise its **Sort point** to where the trunk meets the ground.
- **Problem:** the ground is drawn over the player. **Why:** the map was given a layer. **Fix:** set its layer to **The default layer**.

> **Good to know:** draw layers only say what's drawn in front. Collision [layers](colliders.md#layers) are another thing.

## Related
- [Draw order in game code](../game-code.md#draw-order)
