# 3D, all of it: what stands on what, and in what order

**The order is agreed** (the project lead, 2026-12-27).
Asked for by the project lead on 2026-12-27: plan everything and where it fits before building more, so that nothing is made small and untangled later. The first thing to be made with it all is **a small first-person sandbox**, by the project lead.

This is the map. Each part gets its own steps when its turn comes, and each page is mocked up and approved before it's built. The physics keeps [its own plan](physics-3d-plan.md).

## Six things everything else stands on

These are built properly, once, before what leans on them.

| Ground | What it is | What leans on it |
| --- | --- | --- |
| **The pose** | One place where it's settled how a skeleton stands each tick, in layers, each free to change what the one before said: the animation; animations mixed; what code turns, such as aiming; hands and feet that reach; and last the physics, which takes over some bones or all of them | Animations, ragdolls, staggering, hair and tails, hands on a gun, feet on a slope, things held |
| **The surface** | A material as a file of its own: colour, pictures, shine, roughness, bumps, glow, see-through, and what it's like to touch and hear (which the project's materials say already) | Models, ground, drawn shapes, water, marks, the insides of broken things |
| **The frame** | How a picture's drawn: depth and the ways things face first, then light from hundreds of lamps, then what's done to the finished picture | Every light, shadows, darker corners, fog, soft smoke, marks on walls, glow |
| **The stage** | A small 3D view inside a page: looking round, a floor, a light to turn, what's shown in the middle | The model, animation, material and effect pages |
| **The timeline** | Time along a ruler with things on it: 2D's Skeleton and Moment pages each have one, made into a shared part | Animations and their moments, cutscenes, camera moves |
| **The shape** | A mesh that can be changed: corners, edges and faces, cut, joined and pulled out | Drawing out a level, modelling, breaking, holes for doors |

**A line through the level** (2D's paths, in 3D) is a smaller seventh: rails for a camera, lifts and patrols, rivers, fences and roads.

## Where the rest of the physics fits

| Step | Stands on | When |
| --- | --- | --- |
| 22, joints made by hand: limits dragged as arcs and cones | Nothing new | Part one |
| 22, ready-made doors, bridges, carts and cranes | The starting kit, with everything else that's ready-made | Part five |
| 23, waves, wakes, flow and flooding | Nothing new. One answer to "how high is the water here, now" is asked by the physics and later by its look, so the two never disagree | Part one; its look in part four |
| 24, breaking | Solids are cut already. How the insides look waits for the surface | Part one; the insides' look in part four |
| 25 and 26, ragdolls, getting up, hair and tails | **The pose** | Part three |
| 27, looking back at what happened | 2D's panel is there | Part one |
| 28 and 29, speed, feel, a yard | Nothing new | Part one |
| Two rounds of reviews | All of the physics | The end of part three |

## The parts, in order

### One: the physics that stands on its own

✅ Steps 22 (by hand), 23, 24, 27, 28 and 29. *Ends when:* everything but ragdolls is done, and each number of feel is held by a test.

### Two: models that look right and move

1. **The surface:** ✅ what models already carry (shine, roughness, bumps) is shown; ✅ materials as files, on a page ([drawn and agreed](design/model-page/description.md)). A material says how a thing looks and how it feels.
2. **The stage and the model page** ✅ (drawn with it)**:** looking round a model on its own; its parts, materials and size; what it's solid as. Its bones and animations join them with the next two.
3. **Skeletons drawn by the graphics card,** ✅ many at once: bones and animations are read, and a model's page lists them and plays them.
4. **The pose, with animations in it** ✅**:** played, eased from one to another, over some bones only, and turned by code, on a model's card and in code; still to come, mixed by a number, such as walking into running by speed, or by two, for walking sideways. Legs run while arms aim. What plays is chosen **both ways:** by code or a flow, as in 2D, or by a page of states with arrows between them, on the graph editor there is. A page of states says the same few things to the pose as code does, so there's one player under both, and code can always ask and overrule.
5. **The animation page** ✅ ([drawn and agreed](design/animations/description.md)), on the shared timeline: trimmed, sped up, cut into several, feet found, moments, what code hears, what a swing strikes, and climbs and rolls that move the body. They're brought in and adjusted, not made from nothing: trimmed, looped, sped up; where feet land and a swing hits, with sounds and moments there. Animations from another file with the same bones.
6. **Reaching** ✅**:** two hands on what's held, feet on slopes, a head that looks. Things fastened to a bone.

*Ends when:* a hero walks, runs, turns and aims on a slope with something in his hands.

### Three: ragdolls, and the physics finished

Steps 25 and 26, as the last layer of the pose: from a skeleton in one press, its limits shown and dragged on the model page; limp all over or an arm alone; staggering from a hit; getting up again, chest up or down, once there's room; hair and tails. ✅ The page for limbs, hair and tails is as [drawn](design/limbs/description.md). Then the two rounds of reviews. ✅ *Ends when:* twenty fall down some stairs and lie still, and the project lead sets one up unaided.

### Four: light

From the earlier engine's research, and the looks the project lead ranked for it: warm and cosy first, never flat.

1. **The frame:** ✅ lamps, spotlights and their shadows; and a picture kept in more light than a screen shows, which glow and the rest stand on.
2. **Light with a shape:** from the sky above and the ground below, darker corners, shadows sharp near and reaching far. ✅
3. **The finished picture:** brightness that settles as eyes do, glow, colours graded, as [drawn](design/look/description.md). ✅
4. **Water's own look,** and the insides of broken things. ✅

Later: the sky itself, time of day, weather and clouds; fog with light in it; reflections; light that bounces.

### Five: building a level

1. **The shape,** and drawing a level out, as [drawn](design/building/description.md): blocks, rooms, stairs and holes ✅; pulled about by faces, edges and corners ✅; walls one after another, with a piece of its own at each corner ✅; and a line that shapes go along, bent smoothly ✅, and the user's own models along it ✅.
2. **Putting things in place:** straight-on views and two side by side, pieces that snap together, rows and rings of copies, scattering on ground, lining up.
3. **The starting kit:** a player seen from behind and one through his eyes, doors, bridges, lifts, carts, crates.
4. **What follows a line:** carts, lifts, cameras.

### Six: cameras

One part that says where the game's seen from, given to whichever rig is on: through the eyes (with hands of its own, a sway and a kick), over the shoulder, round something, from above, still, along a line, in a room. Easing from one to the next. Shakes and kicks come from moments, as in 2D.

### Seven: effects

2D's effect files and page grown into 3D on the shared stage, not a second system: particles in a room, bits that are models, smoke with soft edges, ribbons and trails, sparks that bounce, and marks left on walls and floors.

**Here the first-person sandbox can be made with everything it needs.** It can be started any time after part two.

### Eight: after the sandbox

- **Making models,** on the shape from part five. The project lead made a map tool once and liked how it felt: a level built of plain blocks, crude, shaped by their corners, edges and faces. That feel is what to aim for in both. He'll say more, and is asked before it's drawn.
- **The sky, weather, fog, reflections and bounced light.**
- **Getting about:** a way round what blocks, and round each other, for whoever walks by themselves.
- **Cutscenes,** on the shared timeline.
- **What 2D has and 3D lacks still:** projectiles, words in the level, a sound's rings in the view, flow nodes for places, saved games' pictures.
- **Big worlds.**

## Kept from being built twice

- **One effect file, one moment file, one sound file** for 2D and 3D.
- **Animations of 3D models are named for code as 2D's are:** `entity.animation: Animation.Run`, whichever model it's played by.
- **The ground's earths become surfaces,** and so do the project's materials, which say already how things feel and sound.
- **Breaking, drawing levels out and making models cut shapes with the same code.**
- **A ragdoll's shapes are also what shots hit.** They're made once, on the model page.
