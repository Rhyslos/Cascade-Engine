# sound/src

Sound files read safely and played.

## Already here, use it

- **A sound's file and its settings:** `Recipe` (`recipe.rs`), read with `recipe::read`
- **Opening a sound file:** `read.rs`: never past its limits, never crashing on a damaged one
- **Playing a sound or music:** `SoundDevice` (`device.rs`) with a `How` (`game.rs`), which keeps to 64 at once
- **A sound's shape, to draw:** `Overview` (`overview.rs`)
- **Trimming silence, making equally loud, a clean join:** `heard`, `equal_gains`, `clean_join` (`listening.rs`)
- **A sound from a few numbers:** `Made` (`making.rs`)
- **Which recording plays next:** `Chooser` (`choosing.rs`)
- **A smaller file for a finished game:** `to_vorbis` (`squeeze.rs`)

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers. |
| `read.rs` | Reading WAV and Ogg files, short ones whole and long ones as they play. |
| `overview.rs` | A sound's loudness over its length, for its picture. |
| `vorbis_check.rs` | Refusing damaged or greedy Ogg files before they're read. |
| `vorbis_stream.rs` | Reading an Ogg a packet at a time. |
| `card.rs` | The sound card itself: opened as a project asks, followed when it changes or goes, and done without while there's none. |
| `device.rs` | The sound card, a test one or none, and the Library's preview. |
| `game.rs` | The game's sounds and music: starting one as `How` says, which gives way when too many play, and the player's volumes. |
| `recipe.rs` | A sound as people make one, and its `.csound` file: recordings or the numbers it's made from, and how it plays. |
| `choosing.rs` | Which recording plays next, how loud and how high. |
| `making.rs` | Sounds made from a few numbers: a coin, a jump, a bang. |
| `squeeze.rs` | Sounds made smaller for a finished game, as Ogg Vorbis at so many kilobits a second. |
| `listening.rs` | Told from samples: where a sound is heard, how loud it is beside others, a clean join for music. |
| `tests.rs` | The crate's tests. |
