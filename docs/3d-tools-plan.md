# 3D's tools: what's missing, and in what order

Asked for by the project lead on 2026-12-27, to be built once the 3D physics is finished ([physics-3d-plan.md](physics-3d-plan.md)). The first thing to be made with them is **a small first-person sandbox**, by the project lead, so what it needs comes first. This is a list to choose from, not a plan yet: each page is mocked up and approved before it's built.

## Asked for

| What | What there is today | What it needs |
| --- | --- | --- |
| **A page for a model** | A picture in the Library, and its card | Looking round it on its own; its parts, materials, bones and animations; how big it is and which way up; what it's solid as |
| **Particles in 3D** | Effects are flat | The same effect files and page, in a room to look round; marks left on walls and floors; trails |
| **Building a world** | Shapes, models, ground with brushes | Drawing shapes out on the grid; scattering; pieces that snap together; copies in rows; straight-on views, and two side by side |
| **Making models** | Drawn outlines raised up | The project lead has ideas for it, and is asked before anything's drawn. The earlier engine's shapes, edited by points, edges and faces, are a start |
| **Light** | One sun, one shadow map, a painted sky, fog | The earlier engine's plan: lamps, light by direction, darker corners, shadows near and far, real brightness and glow; then the sky, time of day, weather and clouds; then fog with light in it, reflections and light that bounces |
| **Camera rigs** | One that goes round something, or sees with its eyes | First person with hands and a sway, over the shoulder, from above, fixed, along a rail; going smoothly from one to another |

## Found missing beside 2D

- **Materials that look like something:** shine, roughness and bumps, which come in with models but aren't shown. Light is worth little without them, so they go with it.
- **Animations of models:** played, mixed, and with things that happen on a frame.
- **Getting about:** a way round what blocks, for whoever walks by themselves.
- **From 2D, not in 3D yet:** paths and following them, projectiles, trails, words in the level, ready-made things to start from, lining up and scattering, a sound's rings in the view, flow nodes for places, and saved games' pictures.

## A first order, for the sandbox

1. A page for a model, with its materials shown as they are.
2. Lamps, better shadows, and light with a shape.
3. Building a world: drawing shapes out, snapping, straight-on views.
4. Camera rigs, first person first.
5. Particles, and marks where shots land.
6. Animations.
7. Making models.
8. The sky, weather and light that bounces; getting about; the rest.
