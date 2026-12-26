# Project settings

> The game's own settings: its picture, its keys, its tags and layers, and more.

## When to use it
Set the picture's size before you draw much art. The rest can wait until you need it.

## How to use it
1. Choose **File › Project settings…**
2. Pick a page on the left, or type in **Search settings**.
3. Change it. It's kept at once. A dot before a setting means it's changed from what a new project has.

![Project settings, on the Picture page](pictures/project-settings.png)
The small pictures under **Other shapes** show how the game would look on different screens.

## Settings
| Page | What's there |
|---|---|
| **Identity** | The game's version, and who made it. |
| **Starting** | The first level, and the picture shown while the game loads. |
| **Picture** | How many pixels the game's picture has (320 by 180 in a new project), how many pixels make a unit (16), and how it fills a bigger screen. |
| **Window** | How the game's own window opens, and what the game does while another is in front. |
| **Time** | Ticks a second (60) and random numbers. |
| **Pictures** | **Sharp pixels** for pixel art, **Smooth** for painted art. |
| **Graphics** | What the game is drawn with, and how smoothly ([Exporting](exporting.md#how-it-runs-on-other-computers)). |
| **Draw layers** | What's in front of what ([Draw order](draw-order.md)). |
| **Palettes** | Sets of colours a picture can be shown in ([Palettes](light-trails-palettes.md#palettes)). |
| **Sound** | How loud the game is made, how music changes, and how far off sounds are heard ([Sound](sound.md)). |
| **Physics** | The steepest ground a walker walks up, how hard gravity pulls bodies, and Full or Legacy movement ([Physics](physics.md)). |
| **Materials** | What things are made of: how they grip, bounce, weigh and sound ([Materials](physics.md#materials)). |
| **Layers** | Names for the collision layers ([Colliders](colliders.md#layers)). |
| **Actions** | The game's keys ([below](#the-games-keys)). |
| **Gamepad** | How far a stick leans before it counts, and rumble. |
| **Mouse** | What the mouse points with, and when it hides. |
| **Tags** | The labels entities can have. |
| **Languages** | The languages the game's words are in ([Languages](languages.md)). |
| **Logs and reports** | What the game writes down, to find what went wrong on a player's computer. |
| **While playing** | Things to show while testing ([Finding problems](finding-problems.md)). |

## The game's keys
Code never asks about a key. It asks about an **action**, such as Jump, and this page says which keys do it. So the keys can change without touching the code, and a gamepad works by itself.

![The Actions page](pictures/input-page.png)
Each action with its keys. The box at the bottom right shows an action as you press it.

1. Click **+ Add action**, and name it: `Attack`.
2. Choose its **Type**. A **Button** is pressed or not. An **Axis** has a direction, for moving.
3. Click **+ Add binding**, and press the key, mouse button or gamepad button you want.

A new project has two:

| Action | Keys | Gamepad |
|---|---|---|
| **Move**, an axis | `W` `A` `S` `D` and the arrow keys | The left stick, and the arrows |
| **Jump**, a button | `Space` | A |

In code, `Input.isPressed(Action.Attack)` is true on the tick it's pressed.

## Tips and common problems
- **Problem:** a note says one key sets off two actions. **Why:** both have it. **Fix:** nothing, if that's what you want, such as `W` for both up and jump.
- **Problem:** an action isn't offered in code. **Why:** its name has a space, or is one of Cas's own words. **Fix:** use letters and digits, starting with a letter.

## Related
- [Moving a player](moving-a-player.md)
