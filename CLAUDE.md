# Working on Cascade Engine

Cascade Engine (Cascade for short) is a 2D game engine written in Rust, with its own scripting language, Cas. Read [PLAN.md](PLAN.md) before any change: it says what Cascade is for and how work is done. These rules apply to every change.

## 1. No name-dropping

This is the first rule. Plans, decisions, the manual, code and the app never name other companies, products, games or studios, as references or comparisons. Describe the feature, the look or the technique instead ("warm, cosy light"). The project lead keeps their own list of references.

Naming is fine only where it's a technical fact Cascade needs: the licence of code it uses, a paper's author, a file format, or a tool it works with.

## 2. Descriptive files, always current

They're there so nothing is built twice: whoever works here next finds what already exists and uses it. They only do that while they're short enough to be read whole.

- **Every folder has a `description.md`**, in this shape:
  - **"Already here, use it"** at the top: the shared parts in this folder, each as the job and what does it ("Writing a file safely: …"). Left out when there are none.
  - **A row for each file and subfolder:** one or two sentences on what it's for and when to open it.
  - **Never** history, pull request numbers, lists of what a test file checks, or how the code works inside. That's for git and for the code's own comments.
- **Read before working.** Before working on a file, read the `description.md` of its folder and the folders around it, so you know what already exists. Never make a file or a part that duplicates one already there.
- **Update after working.** When you add something, add it to the `description.md`. When you change, move, rename or remove something, change that part of the `description.md` in the same pull request.
- **Descriptions are never out of date.** A `description.md` that doesn't match what's in its folder is a bug.
- **A test checks them** (`crates/app/src/descriptions_tests.rs`): every file and folder listed, nothing listed that's gone, no row over 400 letters, and every shared part named still in the code. A `_tests.rs` file named after the file it tests needs no row.
- **Tools without a UI are listed in [docs/no-ui-yet.md](docs/no-ui-yet.md).** Before building a UI, check there: the tool may exist already, so build on it instead of making it again. A change that adds a tool with no way to use it in the editor adds it there; a change that gives one a UI takes it off.

### Comments in the code

- **One line above a function, type, field or file saying what it does.** The build asks for one on everything public; on the rest, only when the name doesn't already say it. A second or third line only when whoever uses it needs to know more.
- **A short note where the code looks wrong but isn't,** saying why, so nobody "fixes" it and brings the old bug back.
- **Nothing else:** no discussion, no history, no pull request numbers, no dates, and nothing that repeats what the code says. Older comments are cut down when the code they're on is worked on.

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

   Work that helps one of them comes first. Anything else waits until a game asks for it, but isn't forbidden. The list is a guide, changed whenever ideas change.
3. **Tiny features, solid foundations.** Each feature is built in its smallest useful version, and grows later when a game needs more. What game code can do reasonably is a recipe for the manual (made later), not an engine feature. The ground systems everything stands on (drawing, draw order and depth, coordinates, the camera, the frame loop, entities) are built properly from the start.
4. **Cheapest game first.** The games are made possible in order of cost, so one can be made as soon as possible instead of all waiting for the most expensive.
5. **Dialogue and physics are the exceptions:** each is built in full. For physics, its complete version is its smallest (the project lead, 2026-12-26; [docs/physics-plan.md](docs/physics-plan.md)).
6. **Games are made *with* Cascade, never built into it.** Engine features are general tools any game can use. A particular game is only ever an example.
7. **Game-specific systems stay out of the engine.** Squads, campaigns, inventories, quests and shops belong in games.
8. **2D first.** Parts that aren't purely 2D are built so 3D can use them later, but nothing is designed for 3D yet.
9. **Only the next feature is planned,** and only as much as it needs.
10. **One small feature per pull request** (a big one split into a few), asked for by the project lead.
11. **Light by default.** Every change takes the light path for now: the smallest checks and docs that do the job.
12. **A fresh chat for each feature or few,** so long conversations aren't re-read on every step.
13. **One line of work.** One builder at a time, never several agents building parts in parallel. A helper may take one bounded job, such as a review or a search, and hand its result back. Writing the manual in a batch is the exception: several helpers may write it together (the project lead, 2026-12-20).
14. **The Cas language changes only when the project lead says so.** When something is better solved in Cas, show the project lead the problem and the choices, and wait for a yes to that change. After that yes, whoever builds the engine may make it in Cas too.
15. **Documentation work merges at once,** without waiting for GitHub's checks. When it changes a `description.md`, run the test that checks them first (`cargo test -p app every_description`). A change that touches code waits for the checks.

## 5. Every change meets these

Most of what two usability checks found came from a few repeated slips. Each pull request is checked against this list before it's opened, instead of finding them again later:

1. **Names code can use.** Every name the editor makes (a picture's pieces, a clip, a copy, a file) is one game code can use as it is: a letter first, then letters and digits, no spaces (`Knight1`, not `knight 1`). Anything the user names can be renamed where it's shown.
2. **New things go where they belong.** A new file goes in its kind's place in the project (or a folder the user chose), never in whatever folder the Library happens to show, and is named after what it's for (the entity's name for its code).
3. **Code opens in the editor.** Nothing is handed to the computer's own programs unasked.
4. **Lists behave alike.** Every list of the user's things has rename in place, a right-click menu (Rename, Duplicate, Delete) and drag to reorder, from the shared parts.
5. **Nothing moves under the mouse.** A click never makes rows above another click's target appear, disappear or change order; a menu lists the same items in the same order every time (greyed, not hidden).
6. **Keys behave alike.** Esc closes what's open (a menu, then a field) and nothing more; Enter keeps; Ctrl + S saves what's in front; typing in a field never reaches the game or the editor's own keys.
7. **One way to save.** A change is kept the same way on every page.
8. **Mistakes say how to fix them,** in words, naming the place, with a fix that can actually be done where the mistake is.
9. **The guide matches.** What the docs say code can do, it can do. The manual and `docs/game-code.md` are written in batches, only when the project lead asks (2026-12-20), not with every change; until a batch, a change never makes them say something wrong, but needn't add what's new. The folders' `description.md` files stay current with every change, as section 2 says.

## 6. Tests and usability checks

- **Interaction is tested in the shared parts, once.** Clicks, focus, menus, Esc and typing live in `crates/app/src/ui/`; their rules are tested there with the test window, so every page that uses them is covered.
- **Usability checks with helpers are rare:** at most once per phase, and only when the project lead asks. Two or three helpers, on a cheaper model, aimed at what's new, checking through `--play` scripts and tests more than screenshots, each with a fixed limit on its work.

---

More rules are added back when they're needed. The full list of the earlier engine's rules is kept outside this repo for reference.
