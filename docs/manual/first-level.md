# Getting started: your first level

> Build a small level from an empty project, step by step: ground to run on, a player that runs and jumps, a slime that walks back and forth and hurts, coins to collect, and a door to the next level. Along the way you learn the editor and your first Cas code.

## When to use it
Start here if you're new to Cascade, to Cas, or to making games at all. It takes about an hour, and needs no art of your own: the pictures are below, ready to save.

You'll learn:

- the editor's parts: the [Library](library.md), the view, [Properties](properties.md) and the [Level list](level-list.md);
- [entities and components](concepts.md): how everything in a game is built;
- [tile maps](tile-maps.md), for painting a level;
- writing [components in Cas](game-code-basics.md): settings, `update`, events, and one file using another.

Each step says *why* as well as *what*, so you can change things and make the level your own. Where a step uses a part of Cascade, it links to that part's own chapter.

![The four ground tiles](pictures/save-tiles.png)
![The hero](pictures/save-hero.png)
![The slime](pictures/save-slime.png)
![A coin](pictures/save-coin.png)
![A door](pictures/save-door.png)

Save the five pictures now. Your browser puts them in its downloads folder.

## How to use it

### 1. Make a project
A [project](projects.md) is a folder that holds everything your game is made of. A **level** is one place in it: a room, a stage, a menu.

1. Open Cascade. The window that opens is the launcher.
2. Click **New project**, type `Hollow`, and click **Make the project**.

![The New project window](pictures/new-project.png)
The project's name makes its folder. **Make it in** says where the folder goes.

Cascade makes the folder with an empty level in it, called `main`, and opens the editor on it. The big middle part is **the view**: the level, seen from the front. The Library along the bottom shows the project's files.

### 2. Bring in the pictures
1. In the Library, right-click an empty spot and choose **New folder**. Call it `art`.
2. Double-click the folder to open it.
3. Right-click inside it and choose **Import…**. Pick the five pictures you saved, and open them.

They're copied into the folder, so the ones you saved can go.

![The Library showing the five pictures](pictures/first-pictures.png)
The pictures in the Library. The folders are on the left, and what's in the picked one on the right.

> **Good to know:** you can also drag files from your computer straight onto the editor's window. Cascade uses `.png` pictures, `.wav` and `.ogg` sounds, and `.ttf` and `.otf` fonts.

### 3. Cut the tiles
The ground is painted from small square pictures, called tiles. `tiles.png` holds four of them side by side, so first Cascade needs to know where each one is. That's what a [sprite sheet](sprite-sheets.md) says.

1. In the Library, right-click `tiles.png` and choose **Create sprite sheet**.
2. It opens on a tab of its own, already cut into four pieces of 16 by 16 pixels: `Tiles1` (grass), `Tiles2` (earth), `Tiles3` (stone) and `Tiles4` (planks).
3. Press `Ctrl + S` to save it.

![The sprite sheet's page, with the picture cut into four pieces](pictures/first-sheet.png)
Each blue box is a piece. Under **Grid**, on the right, is the size they're cut in.

### 4. Make a tile map
A [tile map](tile-maps.md) is a grid you paint tiles onto.

1. Choose **File › New tile map…**, keep the name `Ground`, and click **Make**.
2. Its page opens. Click the **+** at the top left, over **Sprite sheets**, and choose **TilesSheet**. The four tiles show at the bottom.
3. Press `Ctrl + S`.
4. Click the **main** tab, at the top, to go back to the level.
5. In the Library, click the project's name (**Hollow**) to leave the `art` folder, and **drag `Ground.cmap` into the view**.
6. It's picked, so [Properties](properties.md), on the right, shows it. Under **Transform**, make its **Position** `0` and `0`, so its cells line up with the grid.

### 5. Paint the level
While the tile map is picked, the painting tools show in the view, over the other tools, and its tiles show along the bottom.

1. Press `U` for the **Rectangle** tool.
2. Click **Tiles2**, the earth, at the bottom. Then drag a wide rectangle across the lower part of the view, with its top one row under the red line.
3. Click **Tiles1**, the grass, and drag a single row along the top of the earth. The grass's top is now at height -1.
4. Click **Tiles4**, the planks, and drag two platforms: one with its top 2 cells over the grass, to the right of the middle, and one 2 cells higher, further right.
5. Click **Tiles3**, the stone, and drag a wall up each end of the ground, so nobody can run off it.
6. Press `Esc` to put the tool down.

![Painting the ground in the view](pictures/first-painting.png)
The ground being painted. The right mouse button empties cells, and `Ctrl + Z` takes back a stroke.

Now make it solid. Painted tiles are only a picture until the map has a collider:

1. At the top of Properties, click **+ Component** and choose **Collider**.
2. Its **Shape** is **Tiles** already: every painted cell blocks.
3. Press `Ctrl + S` to save the level.

![The + Component menu](pictures/component-menu.png)
Everything an entity can be is a **component**, added here.

**Why 2 cells higher?** The player you're about to add jumps 3 units high, and a cell of 16 pixels is one unit. When the player is picked, the view draws its jump, so you can always see what it can reach.

### 6. Add the player
1. At the top, click **Create › Entity**, and choose **Platformer player**.
2. Keep the name `Player`, and click **Make**.

![The New entity window with its templates](pictures/new-entity.png)
The templates are entities ready to use. The line under the tiles says what the picked one does.

A little green creature appears in the middle of the view. It's the picture anything has until you choose one. This did two things: it made a file, `Player.centity`, in the Library, and it placed **a copy** of it in the level. Change the file, and every copy follows ([Saved entities](saved-entities.md)).

3. Under **Transform**, make its **Position** `-10` and `-1`: near the left wall, standing on the grass.
4. Under **Copy**, at the top of Properties, click **Open the file**. The player opens on a tab of its own.
5. Click **Player** in the list on the left.
6. On its **Look** card, click the **Picture** box and choose **hero**.
7. Press `Ctrl + S`.

![The player's file, with its picture chosen](pictures/first-player.png)
The player on its own tab. The yellow line is its jump: 3 units high, and 4.2 units across at a full run.

8. Click the **main** tab, and press **Play** at the top right.

Run with `A` and `D` (or the arrow keys, or a gamepad), and jump with `Space`. Jump up onto the platforms. When you've had enough, press **Stop**: the level goes back to how it was before you pressed Play.

**Why does it work already?** The template came with a [Character](character.md): a ready-made way to run, jump and fall, with a card of settings for how it feels. It came with a [camera](camera.md) following it, too.

### 7. Your first code: turning round
The hero always looks to the right. Let's write a few lines so it looks where it's going.

1. Click the **Player** tab, with **Player** picked in the list.
2. At the top of Properties, click **+ Code**, and choose **New code file…**
3. Call it `Hero`, and click **Make**.

![The + Code menu](pictures/code-menu.png)
**New code file…** makes a file other entities can use too. **Built-in code** keeps the code inside the entity's own file.

The code page opens. Replace everything in it with this, and press `Ctrl + S`:

```cas
-- Hero: turns the player the way it walks.
import Input, Action from "game";

module Hero {
    update {
        Vector2 move: Input.axis(Action.Move);
        is move.x != 0? then {
            entity.mirrored: move.x < 0;
        }
    }
}
end
```

![The code page with the hero's code](pictures/first-code.png)
The code page. `Ctrl + S` saves the code and checks it; mistakes are listed under it, in plain words.

What it says, line by line:

- `import … from "game"` brings in what this file uses from Cascade.
- `module Hero { … }` is a **component** you wrote yourself. It's on the player now, because + Code put it there.
- `update { … }` runs every tick of the game, 60 times a second.
- `Input.axis(Action.Move)` is which way the player is pushing: `move.x` is -1 to the left, 1 to the right, and 0 for neither.
- `is … ? then { … }` asks a question, and does what's in the braces when the answer is yes.
- `entity` is the entity this module is on. `:` gives something a value, so `entity.mirrored: move.x < 0;` turns the picture round when going left.

Click the **Player** tab and press `Ctrl + S` there too, as the player has a new component. Then go to **main** and press **Play**.

![The hero running left in the game](pictures/first-playing.png)
The game plays on a tab of its own. The game has the keys while it's in front; `Shift + Esc` lets go of them.

### 8. A slime that hurts
1. On the **main** tab, click **Create › Entity** and choose **Walking enemy**. Call it `Slime`, and click **Make**.
2. Make its **Position** `0` and `-1`.
3. Click **Open the file**, click **Slime** in the list, and choose the picture **slime**.

This template has code in it already: it walks, and turns round at walls and at the edges of platforms. You can read it with **Open code**, on its card further down Properties.

It walks, but it doesn't hurt. For that, the slime has to notice the player, and that's what a [zone](zones.md) does: a place that blocks nothing and tells code what comes in.

4. Click **+ Component** and choose **Zone**.
5. Scroll down to its card, and make its **Size** `1.2` and `1.2`: a little bigger than the slime, so touching it counts.

![The slime's Zone card](pictures/slime-zone.png)
A zone a little bigger than the slime itself.

6. Scroll back up, click **+ Code › New code file…**, and call it `Hurts`. Write this in it, and press `Ctrl + S`:

```cas
-- Hurts: whatever this is on hurts the hero that touches it.
import Entity from "game";
import Hero from "Hero";

module Hurts {
    link entity.Entered: touched;
    method touched(Entity who) {
        Hero hero: who.get(Hero);
        is hero != nothing? then {
            hero.hurt(entity.position);
        }
    }
}
end
```

- `link entity.Entered: touched;` says: when something comes into this entity's zone, run the method `touched`.
- `who.get(Hero)` asks whether what came in has a `Hero` on it. For anything else, a coin say, it gives `nothing`.

![Three mistakes listed under the code](pictures/code-mistakes.png)
Three mistakes, and each says how to fix it. That's fine: the hero can't be hurt yet.

`Hurts` needs two things from `Hero`: to be allowed to use it (`export`), and a method called `hurt`.

7. Click the **Slime** tab and press `Ctrl + S`.
8. In the Library, double-click `Hero.cas`. Replace all of it with this, and press `Ctrl + S`:

```cas
-- Hero: turns the player the way it walks, and keeps its hearts.
import Input, Action from "game";

export module Hero {
    int hearts: 3 (1..10, "How many hits it can take");
    private int left: 0;
    private bool safe: false;
    private Vector2 start: [0, 0];
    init {
        left: hearts;
        start: entity.position;
    }
    update {
        Vector2 move: Input.axis(Action.Move);
        is move.x != 0? then {
            entity.mirrored: move.x < 0;
        }
    }
    method hurt(Vector2 from) {
        is safe? then {
            return;
        }
        safe: true;
        after 1 {
            safe: false;
        }
        left -: 1;
        is left <= 0? then {
            left: hearts;
            entity.position: start;
            return;
        }
        float way: either entity.position.x < from.x? -1 or 1;
        entity.push([way * 12, 7]);
        entity.flash: [1, 1, 1, 0.8];
        after 0.15 {
            entity.flash: nothing;
        }
    }
}
end
```

What's new:

- `int hearts: 3 (1..10, "…")` is a **setting**: it shows on the Hero card in Properties, with a slider from 1 to 10 and those words under it.
- `private` fields are the hero's own business, and don't show there.
- `init { … }` runs once, as the game starts.
- `method hurt(…)` is something other code can ask the hero to do. It takes away a heart, pushes the hero away from what hurt it, and flashes it white for a moment. With no hearts left, the hero goes back to the start.
- `after 1 { … }` waits a second, then does what's in the braces. Here it gives the hero a second in which nothing hurts, so one touch isn't three.

Go to **main**, press `Ctrl + S`, and press **Play**. Walk into the slime. Then jump over it.

### 9. Coins
1. **Create › Entity › Coin**. Keep the name `Coin`.
2. Make its **Position** `-5` and `-1`.
3. **Open the file**, click **Coin** in the list, choose the picture **coin**, and press `Ctrl + S`.
4. Go back to **main**. Drag `Coin.centity` from the Library onto each platform. Each is another copy of the same file. Type a **Position** of `4` and `1`, and `9` and `3`, if you'd like them exact.

The coins work already: the template's code adds to `CoinCount.total` when the player touches one, and takes the coin away. Now show the count.

5. Choose **File › New screen…** and call it `Hud`. A [screen](screens.md) is what's drawn over the game.
6. With nothing picked, tick **Stays when the level changes**, on the right.
7. Click **Title** in the list of elements. In **Words**, on the right, type `Coins {CoinCount.total}`, and press `Ctrl + S`.

![The Hud screen, with its words](pictures/first-screen.png)
What's between `{` and `}` is read from the game, every tick.

8. Go to **main** and press `Esc`, so nothing is picked. Properties shows the level itself. Click **+ Screen** and choose **Hud**.
9. Press `Ctrl + S`, and play.

### 10. Keep the camera in the room
By the left wall, the camera shows what's outside the level. A **camera area** is a room the camera stays in.

1. On the **Player** tab, click **Camera** in the list, under Player. Tick **Stays inside its camera areas**, and press `Ctrl + S`.
2. On **main**, click **Create › Entity › Empty entity**, type `Room`, and press `Enter`.
3. Make its **Position** `0` and `0`.
4. **+ Component › Camera area**. It's the orange box. Make its **Size** `26` and `14`, and its **Offset** `0` and `-1`, so it covers what you painted. You can drag the squares on its edges instead.
5. Press `Ctrl + S`, and play.

![The level with its camera area](pictures/first-room.png)
The orange box is the room. The blue one is what the camera shows from where it is now.

### 11. A door to the next level
First, somewhere for the door to go:

1. Choose **File › New level…** and call it `Cave`. It opens on a tab of its own, empty.
2. Drag `Ground.cmap` in from the Library, make its **Position** `0` and `0`, and paint a cave with the stone. Give it a **Collider**, as before.
3. Drag `Player.centity` in, and a `Coin.centity` for a reward. Stand them on the floor.
4. Press `Ctrl + S`.

![The cave](pictures/first-cave.png)
The cave uses the same tile map, player and coin files as the first level.

Then the door:

5. On the **main** tab, open `art` in the Library, and drag `door.png` onto the top platform. Dragging a picture into the view makes an entity that shows it. Make its **Position** `11` and `3`.
6. **+ Component › Zone**.
7. **+ Code › New code file…**, call it `Door`, write this, and press `Ctrl + S`:

```cas
-- Door: the player walking in goes to the next level.
import Entity, LevelFile, Tag, World from "game";

module Door {
    LevelFile leadsTo: LevelFile.Main;
    link entity.Entered: walkedIn;
    method walkedIn(Entity who) {
        is who.hasTag(Tag.Player)? then {
            World.changeLevel(leadsTo);
        }
    }
}
end
```

![The door's code](pictures/first-door-code.png)
`leadsTo` is a setting too: a level, chosen for each door.

8. Go back to **main** and scroll down to the **Door** card. Its **Leads to** is a list of your levels. Choose **Cave**.

![Choosing where the door leads](pictures/door-leads-to.png)
Every level in the project is in the list, and a new one joins it by itself.

9. Press `Ctrl + S`, and play it from start to end: over the slime, up the platforms, and through the door. The coins you found are still counted in the cave.

**Why are they?** `CoinCount` is a **single module**: one for the whole game, not one for each entity. The entities of a level go away when you leave it, and single modules stay ([Levels and saving](levels-and-saving.md)).

### 12. Where to go next
You've made a level with everything a platformer is built from. Some small next steps, from easy to harder:

- **Make it feel different:** change **Run speed**, and **Height** under **Jumping**, on the player's [Character](character.md) card.
- **Show the hearts:** keep them in a `single module`, as `CoinCount` does, and add a **Bar** to the Hud ([Health, coins and a HUD](health-coins-hud.md)).
- **Give the hero a walk:** draw a few pictures of it walking, and make them into [animations](clips.md).
- **Add a moving platform:** it's a template too ([Paths](paths.md)).
- **Add sounds:** a jump, a coin, some music ([Sound and music](sound.md)).
- **Make a level that's yours:** the best way to learn is to need something, and find out how.

## Tips and common problems
- **Problem:** the player falls through the ground. **Why:** the tile map has no collider. **Fix:** pick **Ground** in the Level list, then **+ Component › Collider**.
- **Problem:** the game stands still when you press Play, and the Problems tab has a number on it. **Why:** there's a mistake in the code. **Fix:** press **Stop**, click **Problems**, and click the mistake to go to its line.
- **Problem:** a change to the player or the slime doesn't show in the level. **Why:** its file isn't saved. A tab with a dot after its name has changes not saved. **Fix:** go to that tab and press `Ctrl + S`.
- **Problem:** the coins don't disappear. **Why:** the player has lost its **Player** tag. **Fix:** on the Player tab, click **+ Tag** and choose **Player**.
- **Problem:** the screen's words show `{CoinCount.total}` in Problems. **Why:** the coin's file has another name, and its count is named after it. **Fix:** use that name: a file called `Gem` counts in `GemCount.total`.

## Related
- [The editor's parts](interface-tour.md)
- [Ideas to know](concepts.md)
- [Game code: the basics](game-code-basics.md)
- The finished level is in Cascade's code on GitHub, in [samples/first-level](../../samples/first-level).
