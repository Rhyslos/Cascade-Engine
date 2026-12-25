# tools

| File | What it's for |
| --- | --- |
| `make.py` | Makes the pictures, sheet, tile map, animations, tunes, screens, project file, timetable and levels (`python3 tools/make.py`, from the sample's folder, with Pillow and ffmpeg). Run again, it makes them the same, with the same IDs. |
| `dig.py` | Finds the way down the mine by playing it, and writes `mine.txt`: run again when a floor, a slime or the farmer changes. |
| `play.py` | Writes the week's play-through, `playthrough.txt`. |
| `year.py` | Writes the year's play-through, `year.txt`, from `play.py`'s days and `dig.py`'s digging. |
