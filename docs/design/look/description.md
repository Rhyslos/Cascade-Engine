# The finished picture

How a 3D level's picture is finished: the *The picture* card in a level's Properties, and the pill that shows the level with and without it. Agreed with the project lead on 2026-12-30, as drawn. Built in `picture_card3d.rs`, in the app's `editor` folder, and `finish.rs`, in `render`.

- **A look is a file,** as a material is: several levels share one, and changing it changes them all. Code goes from one to another, at once or over some seconds: `World.setLook(Look.LitWindows, 2);`.
- **The card:** which look, Brightness (Settles or Stays), Glow, Warmth, Colourful, Contrast, Dark parts, Bright parts and Edges darker.
- **Compare** draws a line down the view, dragged across: with the look on one side of it and without on the other.

| Name | What it is |
|---|---|
| `night.png` | The card and the view at night, by lamplight. |
| `evening.png` | The same in the evening. |
