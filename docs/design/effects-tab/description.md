# The Effects tab, mocked up

The Effects tab's design, signed off by the project lead on 2026-12-10, for Alpha 1's Milestone 1 (particles). The yellow notes explain the picture; they aren't part of the design.

| File | What it is |
|---|---|
| `effects-tab.png` | The mock-up: Effects as a top tab beside Home, the project's effects listed on the left, a looping preview over a grid with Restart and Pause, one emitter as a column of five cards in a fixed order (Spawn › Burst, Start › Particle, Update › Gravity and Colour over life, Draw › Look), and the picked card's settings in Properties. |
| `effects-tab.html` | The page the picture was drawn from, to draw it again after a change. |

## What was decided with it (the project lead, 2026-12-10)

- **Effects is a tab of its own, where every particle tool lives from now on.** It starts as small as it can: one emitter and five cards. More emitter columns, + Module, curves, flipbooks, trails, the pixel mode and a performance panel slot into this same layout later, when a game needs them.
- **An effect is a file in the Library** (`.ceffect`), placed in a level with **+ Component › Effect** on the Home tab (effects that stay, a torch) and played by game code with `Effects.play(EffectFile.Sparks, at)` (bursts, a hit). Both.
- **A particle's look:** square pixels (the default, for pixel art), soft round dots, or any picture from the project.
- **Made from the earlier engine's effects plans** as reference only: the preview-and-stack layout, effects as decoration that never change the game, and the stages a particle goes through. The rest of that plan (graphs, the GPU, light from effects, baking) is far off and isn't prepared for beyond the layout.
