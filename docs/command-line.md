# The command line

Cascade can do a few things from a command prompt, with no window: useful before updating Cascade on a project that matters, or to let a script check a game.

## Checking a project

```text
cascade-engine --check-project "C:\Games\Meadow"
```

This opens the project as the editor would and looks for every problem the editor's **Problems** tab would show, then says whether the project checks out:

- every level, entity file, animations file and screen that can't be read, or has mistakes;
- mistakes in the game's code (each with its file and line), and links to methods that aren't there;
- tags that aren't in Project settings.

The report is printed, and kept in the project as `.reports/check-project.txt` (hidden from the Library). On Windows the finished program has no console to print to, so open that file. The check ends with 1 if there's an error, 0 if not (warnings don't fail it), and 2 if the project can't be opened, so a script can tell.

### Playing it for a moment too

```text
cascade-engine --check-project "C:\Games\Meadow" --smoke 120
```

`--smoke` and a number of ticks also plays the project's first level for that long with nothing pressed, just as **Play** would. Any error or warning the Console says fails the check, each with the tick it was said on (`FAIL  tick 4  WARN  …`), and so does game code stopping. It's the quickest way to know the game *starts*: code can be free of mistakes and still stop on its first tick.

Pictures are checked as being there, not drawn: a damaged picture file is only found when the editor shows it.

Opening a project this way does what opening it in the editor does, such as giving new files their IDs; it never changes levels, code or settings.

## Playing a game with no window

```text
cascade-engine --play "C:\Games\Meadow" --inputs walk.txt
```

This plays the project's first level just as **Play** would, with no window, and prints each line the Console says with the tick it was said on (`tick 30  INFO  jumped`), then how it went. Game code's `print` shows up here, which makes it a quick way to see what a game does.

- **A level:** name it after the project, by its place in the project: `--play "C:\Games\Meadow" caves/deep.clevel`.
- **How long:** `--ticks 600` plays 600 ticks (the game's ticks a second are in Project settings). Without it, a script plays to its last step and a tick more; with no script, ten seconds.
- **Input:** `--inputs walk.txt` plays a script of input: a line a step, the tick first (the first is 1), then `press` or `release`, then the input as Project settings › Input names it (`Mouse Left` for the mouse's button). Lines starting with `#` are notes.

  ```text
  # Walk right for a second, jumping half way.
  1 press D
  30 press Space
  32 release Space
  60 release D
  # Aim up and to the right, and fire.
  70 point 12, 4.5
  70 press Mouse Left
  72 release Mouse Left
  ```

  **`point`** moves the mouse to a place in the world, across and up in units, as game code's `Input.pointer()` reads it. It stays there until the next `point`, as a mouse left alone does, and is `[0, 0]` before the first. A place in the world, not on the screen, so a script aims at the same thing wherever the camera is.

It ends with 1 if the Console said an error (game code stopping is one), 0 if not, and 2 if it couldn't start. Nothing it plays is saved into the project; a game that saves writes into the project's `.saves` folder, as in the editor.

## Exporting a game

```text
cascade-engine --export "C:\Games\Meadow"
```

This makes the finished game: a folder in the project, `exports\Windows`, with the game's program and its files in one beside it. Copy the folder anywhere and start the program: it needs neither Cascade nor the project. The last one stays until the new one is whole.

`--play` plays a finished game too, given its `.cpack` file: `--play "C:\Games\Meadow\exports\Windows\Meadow.cpack" --inputs walk.txt`. What it saves is thrown away.

It ends with 0 if the game is made, 1 if it can't be (a mistake in its code is one reason), and 2 if the project can't be opened.

`cascade-engine --help` lists everything the command line can do.
