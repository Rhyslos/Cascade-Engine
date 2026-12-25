# The plan

## What Cascade is

Cascade Engine (Cascade for short) is a game engine for making 2D games, written in Rust. Games are written in **Cas**, its own scripting language, made only for making games.

Cascade is a fresh start after an earlier engine grew too big to follow. It's built so the project lead understands every part: one small feature at a time, each tried as soon as it's built.

## The games it's for

Cascade is judged by the games it makes well:
- a farming and life game (single player): crops through the seasons, a town of villagers to get to know, mines below;
- a platformer;
- a 2D combat game: a platformer with sword fighting, or a side-view shooter.
- a card battler: two players, lanes, decks of cards, and an AI to play against (the project lead's own Felor is the one to rebuild).

Once those can be made, Cascade has most of what any 2D game needs.

## Where it's headed

Cascade starts small, but it's built towards bigger games. **Making games comes first; these are a direction, not a gate.** It's fine for Cascade to fall short of them for a long while. What isn't fine is code that's careless or that walls them off, so that reaching them later means starting over:
- **big open worlds,** in 2D now and in 3D later: larger than fits on screen or in one file, loaded in pieces around the player;
- **strategy games with up to 1,000 units** moving and fighting at once, in 2D and later 3D, at a steady 60 frames a second;
- **co-op games for two to four players,** in 2D and 3D, with networking built into the engine.

So every part is built to these rules in its smallest version. They're about the shape of the code, not about tuning it: tuning waits until a game needs it.
1. **A frame costs what's on screen and what changed,** never the whole world. Off-screen things aren't drawn; what didn't change isn't rebuilt or checked again.
2. **Slow work leaves the editor's and the game's thread:** reading folders, loading files, checking the project.
3. **Same inputs, same game.** The game moves in fixed ticks, players act through named input actions, things are known by IDs that stay stable, and game code gets its random numbers from the engine, seeded. Nothing the game does depends on an order that can change between runs or machines. This is what lets two machines play the same game over a network.
4. **Worlds are kept in pieces** (chunks), so a big world is drawn, saved, loaded and sent a piece at a time.
5. **Each stage ends with a scale check:** timed tests at these sizes, run on the same kind of machine each time, so a slow spot is seen early instead of found late. The numbers are kept in [docs/scale.md](docs/scale.md). A slow spot is written down with when it will matter; it's fixed only when a game is held up by it.

## Things in a game: entities

Decided by the project lead (2026-12-02). Everything in a game is an **entity**: a slime, a tree, a tile map, a house. There's one word for it, whether it's made in a level or saved to its own file.
- **An entity** has a name, a place (position, turn, size, mirrored), children that move with it, and what it's made of (a look, a tile map, and later colliders, sounds and game code).
- **Any entity can be saved to its own file,** children and all: a slime, or a house of walls, a door and a lamp.
- **Placing a saved entity makes a copy linked to its file.** Change the file, and every copy changes, except for what a copy changed itself (one slime tinted red stays red).
- **It's shown, never guessed:** a copy has a link icon in the Level list, and its children (from the file) are greyed there, edited in the file instead. A saved entity file has its own icon in the Library and opens to be edited like a level. In Properties, a copy's Copy card lists what it changed, each with a reset back to the file's value.
- **"Module" is left to Cas code,** where it means a piece of code, so the two never get mixed up.

## How work is done

1. **The project lead asks for one small feature,** such as "cut pictures from a sheet".
2. **It's built in its smallest useful version,** with as little code as possible.
   - It's made as a reusable part.
   - Anything already built (a button, a text box) is reused, never made again.
3. **The project lead tries it when they choose.** Each pull request says how to try it, and what they find is fixed next; work doesn't wait for a try.
4. **It grows later,** when a game needs more from it.

**The earlier engine is a parts bin.** Where it already has a working part, the part is copied over and cut down to what the feature needs, rather than written again from nothing. Its code holds fixes for problems that would otherwise be met again.

## Order

**Alpha 1** ([docs/alpha-1.md](docs/alpha-1.md)) is the roadmap from 2026-12-10, each feature with why a game needs it. Games are made possible cheapest first:
1. **The base, and game code in Cas** (done: [docs/rebuild.md](docs/rebuild.md), "Roadmap alpha").
2. **Firefight finished,** the side-view shooter.
3. **The platformer, with sword fighting:** the done list's combat game joins the platformer, standing on the same ground (the project lead, 2026-12-10).
4. **Dialogue, built in full:** the one system worth going all out on. It builds first the interface pieces it stands on (screens as a system, pointer input, tweens, text that fits).
5. **The farming game,** in four slices: the farm, the town, the mines, the seasons (done).
6. **Cascade Flow,** visual scripting: nodes on a graph, turned into Cas (done). It's brought up to date as features come in.
7. **The sound suite** (done).
8. **Game feel:** moments, trails, effects that land, and stopping code (done).
9. **Games of their own:** the player, graphics for any computer, and the Export page (done).

**After Alpha 1** (the project lead, 2026-12-10): the card battler (the project lead's Felor), smaller than the farming game but left out of Alpha 1.

Sound is played from recordings, or made in the engine from a few numbers (a coin, a jump, a bang) on a sound's page.

**Networking, and everything else that isn't purely 2D, is planned as its own thing once the 2D games' pieces are in place,** and built once for 2D and 3D alike rather than twice (the project lead, 2026-12-08). The card battler's online play waits for it.

## The Cas language

- **Built for game code only,** not as a general-purpose language.
- **Runs on Luau.** Cas's own compiler reads and checks the code, and turns it into Luau. While working, a change reloads at once. In a finished game, the code is compiled ahead and kept in the game's pack, beside the program or inside it.
- **The language stays apart from the engine:** the engine adds what game code can use as its own library ([docs/game-code.md](docs/game-code.md)), never as new words in Cas.
- **Ready to be compiled to Rust later,** if it's ever needed. To keep that door open:
  - it stays statically typed;
  - its numbers follow Cas's own rules, not Luau's;
  - nothing in it leans on Luau tricks;
  - the engine's calls are one fixed list;
  - small test programs with expected output prove each version behaves the same.

## Not now

- **3D** and **networking** are built later (see "Where it's headed"); only their ground is laid now.
- **Game code on several cores:** game code runs on one core, which also keeps it the same on every machine. The engine's own heavy work (drawing, loading, finding paths) may use more cores later.
- **Game code in Rust or Lua:** Cas is the only game language.

Each can come back when a game needs it.
