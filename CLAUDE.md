# Working on Cascade Engine

Cascade Engine (Cascade for short) is a 2D game engine written in Rust, with its own scripting language, Cas. Read [PLAN.md](PLAN.md) before any change: it says what Cascade is for and how work is done. These rules apply to every change.

## 1. No name-dropping

This is the first rule. Plans, decisions, the manual, code and the app never name other companies, products, games or studios, as references or comparisons. Describe the feature, the look or the technique instead ("warm, cosy light"). The project lead keeps their own list of references.

Naming is fine only where it's a technical fact Cascade needs: the licence of code it uses, a paper's author, a file format, or a tool it works with.

## 2. Descriptive files, always current

- **Every folder has a `description.md`** saying what's in it: what each file and subfolder is for, and how they fit together.
- **Read before working.** Before working on a file, read the `description.md` of its folder and the folders around it, so you know what already exists. Never make a file or a part that duplicates one already there.
- **Update after working.** When you add something, add it to the `description.md`. When you change, move, rename or remove something, change that part of the `description.md` in the same pull request.
- **Descriptions are never out of date.** A `description.md` that doesn't match what's in its folder is a bug.
- **Tools without a UI are listed in [docs/no-ui-yet.md](docs/no-ui-yet.md).** Before building a UI, check there: the tool may exist already, so build on it instead of making it again. A change that adds a tool with no way to use it in the editor adds it there; a change that gives one a UI takes it off.

## 3. The interface grows with the features

- **The earlier engine, Solis, is the template for the look.** Its design (the project lead's G layout, its colours, sizes, type, icons and shared parts) is how Cascade's finished interface will look.
- **Only the pieces a feature needs are remade,** in the feature's own pull request: a button, a menu row, a tab, an icon. Never the whole interface at once.
- **Remade, not copied blindly:** Solis is the template, and a piece may come out better than Solis's, as long as it looks the same.
- **Every window uses the shared parts** (`crates/app/src/ui/`), never its own version of something already there. A piece that's missing is added there, once.

## 4. How work is chosen and planned

1. **A small, simple engine.** Cascade is judged by the games it makes well.
2. **The "done" list.** These are the games Cascade should make well:
   - a farming and life game (single player): crops through the seasons, a town of villagers to get to know, mines below;
   - a platformer;
   - a 2D combat game, like a platformer with sword fighting or a side-view shooter.
   - a card battler: two players, lanes, decks of cards and an AI to play against (the project lead's Felor).

   Work that helps one of them comes first. Anything else waits until a game asks for it, but isn't forbidden. The list is a guide, changed whenever ideas change.
3. **Tiny features, solid foundations.** Each feature is built in its smallest useful version, and grows later when a game needs more. What game code can do reasonably is a recipe for the manual (made later), not an engine feature. The ground systems everything stands on (drawing, draw order and depth, coordinates, the camera, the frame loop, entities) are built properly from the start.
4. **Cheapest game first.** The games are made possible in order of cost, so one can be made as soon as possible instead of all waiting for the most expensive.
5. **Dialogue is the exception:** when its time comes, it's built in full.
6. **Games are made *with* Cascade, never built into it.** Engine features are general tools any game can use. A particular game is only ever an example.
7. **Game-specific systems stay out of the engine.** Squads, campaigns, inventories, quests and shops belong in games.
8. **2D first.** Parts that aren't purely 2D are built so 3D can use them later, but nothing is designed for 3D yet.
9. **Only the next feature is planned,** and only as much as it needs.
10. **One small feature per pull request** (a big one split into a few), asked for by the project lead.
11. **Light by default.** Every change takes the light path for now: the smallest checks and docs that do the job.
12. **A fresh chat for each feature or few,** so long conversations aren't re-read on every step.
13. **One line of work.** One builder at a time, never several agents building parts in parallel. A helper may take one bounded job, such as a review or a search, and hand its result back.

---

More rules are added back when they're needed. The full list of the earlier engine's rules is kept outside this repo for reference.
