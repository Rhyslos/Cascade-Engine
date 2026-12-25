# Exporting: a game others can play

> Make a finished game from the project, to share with people who don't have Cascade.

## When to use it
When someone else should play it: a friend who tests it, a demo, or the finished game. It's for Windows 10 and later, 64-bit.

## How to use it
1. Choose **File › Export…**.
2. Read **Before you export**, on the right. It says what's worth fixing first, such as a mistake in the code or a missing icon.
3. Under **Made as**, choose a **Folder**, **One file**, or a **Zip** ready to upload.
4. Click **Export Windows**. You can go on working while it's made.

![The Export page](pictures/export.png)
The parts of an export are on the left. The right side says what to know first, and about how big the game will be.

The game goes in the project's `exports` folder. The last one stays until the new one is whole, and has started when it was tried.

**Try it first, without exporting:** **File › Project settings › Graphics** has **Play** under **Try it in its own window**. It plays the game as others will see it, from its first level, as last saved.

## Before you share it
- **Give it a name, a version and an icon** in **File › Project settings › Identity** and **Starting**.
- **Windows may warn** the first time someone starts it, as it doesn't know who made it. **Signing** takes a certificate you buy, and then it knows.
- **Test** instead of **Release**, under **Kind**, makes one with the Console in its corner and mistakes shown in full. Give it to people who help you test.

## Settings
| Setting | What it does |
|---|---|
| **Goes in** | The folder the game is made in. Give each export a folder of its own, away from the project's art and code. |
| **Which levels** | All of them, or only those a demo needs. |
| **Leave out what nothing uses** | Pictures and sounds no level or code names stay out. They're listed first, and **Always in** keeps one whatever happens. |
| **Words your code can ask for** | A word such as `Demo`, so one project makes both the game and its demo. |
| **Kept as** | **Exact** keeps every pixel as you drew it. **Smaller** takes a quarter of the picture memory, and may blur a little. |
| **Quality** | How good music and sounds are kept, against how big they are. |
| **Small updates** | Files keep their places from one export to the next, so players download only what changed. |
| **Locked pack** | Pictures and sounds can't be opened with ordinary tools. It slows the curious, and stops nobody determined. |
| **When code makes a mistake** | Whether the player is told, the game plays on, or it closes. It's always written in the game's log. |
| **Try it** | Starts the finished game by itself, and says if it doesn't draw. |

**More than one export:** **+** over **Exports** adds one with settings of its own, such as a demo. Code asks which it's in:

```cas
import Build, Entity, Feature, LevelFile, World from "game";

module LastDoor {
    link entity.Entered: leave;
    method leave(Entity who) {
        is Build.has(Feature.Demo)? then {
            World.changeLevel(LevelFile.ThanksForPlaying);
        } or {
            World.changeLevel(LevelFile.Mountain);
        }
    }
}
end
```

Nothing has a feature while you play in the editor.

## How it runs on other computers
A finished game finds a way to draw by itself: DirectX 12, then Vulkan, then OpenGL, and last **Compatibility**, which needs no graphics card. You needn't choose anything. These, in **File › Project settings**, are for when you want to:

| Page | Setting | What it does |
|---|---|---|
| **Graphics** | **Vertical sync** | On, the picture never tears. |
| | **Most when away** | Draws less while another window is in front, so a laptop stays cool. |
| | **Between ticks** | Smoother movement on fast screens, shown up to one tick later. |
| | **Players can choose** | What a player picks on the [options screen](sound.md#an-options-screen) counts. |
| **Window** | | Whether it opens in a window or full screen, and what it does while another window is in front. |
| **Starting** | | The picture shown while the game loads. |
| **Logs and reports** | | What the game writes down, so a player can send you what went wrong. |

## Tips and common problems
- **Problem:** the export says a folder has files of the project in it. **Why:** a game is never made among your art or code. **Fix:** choose an empty folder.
- **Problem:** the export says a file wasn't made by it. **Why:** something of yours has the game's name in that folder. **Fix:** move it away, or choose another folder.
- **Problem:** something is missing in the finished game. **Why:** nothing names it where Cascade can see. **Fix:** add it under **Always in**.

## Related
- [Exporting from the command line](../command-line.md#exporting-a-game)
- [Project settings](project-settings.md)
