# Projects and the launcher

> Make, open, rename and delete projects, and keep Cascade itself up to date.

## When to use it
The launcher is the window Cascade opens with. Each game is a **project**: one folder, with everything the game is made of inside it.

![The launcher](pictures/launcher.png)
The launcher before the first project. Your projects are listed here, the one you opened last first.

## How to use it
**Make a project**
1. Click **New project**.
2. Type its name. **Make it in** says which folder it goes in, and **Choose the folder…** picks another.
3. Click **Make the project**. The editor opens on its first level.

**Open one**
- Click it in the list, or click **Open…** and pick its folder.

**Rename or delete one**
- Right-click it. **Rename…** changes the name, the project's file and its folder together. **Forget it here** takes it off the list and leaves its files alone. **Delete…** moves its whole folder to the Recycle Bin.

> **Careful:** close a project's editor before you rename it or move its folder.

## What's in a project's folder
| File | What it is |
|---|---|
| `Hollow.cge` | The project's own file: its name and its [settings](project-settings.md). |
| `main.clevel` | A level. |
| Files ending `.cmeta` | A small file beside each of yours, with the ID Cascade knows it by. |
| `.saves`, `.reports` | Saved games and check reports. The Library doesn't show them. |

The `.cmeta` files are why you can rename and move files freely: levels remember a picture by its ID, not by its name. Keep each beside its file if you move files outside Cascade, and include them if you use version control. `.saves` and `.reports` needn't be.

## Updates
If you installed Cascade with its installer, new versions come by themselves:

1. The launcher's **Updates** page says when a new build is out.
2. **Update now** downloads and checks it.
3. It installs when you close Cascade, or straight away with **Restart to update**.

**Skip this version** hides that one build. Your projects are kept through every update.

> **Good to know:** before updating in the middle of a project that matters, you can check that it still has no problems, from the [command line](../command-line.md).

## Sharing a game
Choose **File › Export…** to make a game others can play without Cascade. It's for Windows 10 and later, 64-bit. **Made as** says what you get: a folder, one file, or a zip ready to upload. You can also export from the [command line](../command-line.md#exporting-a-game).

## Related
- [Getting started: your first level](first-level.md)
- [The Library](library.md)
- [Project settings](project-settings.md)
