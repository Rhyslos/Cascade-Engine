# The finished picture

How a 3D level's picture is finished: the *The picture* card in a level's Properties, and the pill that shows the level with and without it. Agreed with the project lead on 2026-12-30, as drawn.

- **A look is a file,** as a material is: several levels share one, and changing it changes them all. Code fades from one to another: `World.look = Look.LitWindows;`.
- **The card:** which look, Brightness (Settles or Stays), Glow, Warmth, Colourful, Contrast, Dark parts, Bright parts and Edges darker.
- **Compare** draws a line down the view, dragged across: with the look on one side of it and without on the other.

| Name | What it is |
|---|---|
| `night.png` | The card and the view at night, by lamplight. |
| `evening.png` | The same in the evening. |
